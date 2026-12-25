//! Apple's notary service: signing in to it, sending it the app and the image and stapling the app's ticket.

use std::path::Path;
use std::process::{Command, Stdio};

use crate::error::report_cleanup;
use crate::*;

/// Created once with `xcrun notarytool store-credentials notary --apple-id <Apple ID> --team-id <team ID>`.
const PROFILE: &str = "notary";

const KEY_ID: &str = "APP_STORE_CONNECT_KEY_ID";
const ISSUER_ID: &str = "APP_STORE_CONNECT_ISSUER_ID";

/// The arguments notarytool signs in with.
pub(crate) struct Login(Vec<String>);

impl Login {
    /// The App Store Connect key Dango's TestFlight uploads sign in with, else the keychain profile, which macOS does
    /// not hand out while the screen is locked.
    pub(crate) fn of_this_mac() -> Login {
        let named = (std::env::var(KEY_ID).ok(), std::env::var(ISSUER_ID).ok());
        Login::with_key(&home(), named).unwrap_or_else(Login::profile)
    }

    /// The key and issuer `named` by the variables, else the only key in `home`'s `.appstoreconnect` and the issuer
    /// beside it, since a deploy may run in a shell that did not read `.zshrc`.
    fn with_key(home: &Path, named: (Option<String>, Option<String>)) -> Option<Login> {
        let folder = home.join(".appstoreconnect");
        let keys = folder.join("private_keys");
        let key = named.0.or_else(|| only_key(&keys))?;
        let issuer = named.1.or_else(|| {
            let written = std::fs::read_to_string(folder.join("issuer_id")).ok()?;
            Some(written.trim().to_string())
        })?;
        let file = keys.join(format!("AuthKey_{key}.p8"));
        let path = file.is_file().then(|| file.display().to_string())?;
        Some(Login(
            ["--key", &path, "--key-id", &key, "--issuer", &issuer]
                .map(str::to_string)
                .into(),
        ))
    }

    pub(crate) fn profile() -> Login {
        Login(["--keychain-profile", PROFILE].map(str::to_string).into())
    }
}

fn only_key(keys: &Path) -> Option<String> {
    let mut ids = std::fs::read_dir(keys).ok()?.filter_map(|entry| {
        let name = entry.ok()?.file_name();
        let id = name.to_str()?.strip_prefix("AuthKey_")?.strip_suffix(".p8")?;
        Some(id.to_string())
    });
    let id = ids.next()?;
    ids.next().is_none().then_some(id)
}

/// Checked before the build for both processors, which takes many minutes.
pub(crate) fn check_login(sh: &mut dyn Shell, login: &Login) -> Result<(), Error> {
    sh.run(
        Command::new("xcrun")
            .args(["notarytool", "history"])
            .args(&login.0)
            .stdout(Stdio::null()),
    )
    .with_context(|| {
        format!(
            "no usable notarization login: put the App Store Connect key AuthKey_<id>.p8 into \
             ~/.appstoreconnect/private_keys and its issuer into ~/.appstoreconnect/issuer_id, or create the keychain \
             profile with `xcrun notarytool store-credentials {PROFILE} --apple-id <Apple ID> --team-id <team ID>`, \
             which works only while the screen is unlocked"
        )
    })
}

/// The image's own ticket reaches Gatekeeper only when the image is opened in the Finder, and Homebrew copies the app
/// out of it.
pub(crate) fn notarize_app(sh: &mut dyn Shell, login: &Login, app: &Path) -> Result<(), Error> {
    let archive = app.with_extension("zip");
    sh.run(
        Command::new("ditto")
            .args(["-c", "-k", "--keepParent"])
            .arg(app)
            .arg(&archive),
    )?;
    notarize(sh, login, &archive)?;
    files::remove_file(&archive)?;
    sh.run(Command::new("xcrun").args(["stapler", "staple"]).arg(app))
}

pub(crate) fn notarize(sh: &mut dyn Shell, login: &Login, file: &Path) -> Result<(), Error> {
    println!("waiting for Apple's notary service, usually a few minutes");
    let mut submit = Command::new("xcrun");
    submit
        .args(["notarytool", "submit"])
        .args(&login.0)
        .args(["--wait", "--output-format", "json"])
        .arg(file)
        .stderr(Stdio::inherit());
    let out = sh
        .output(&mut submit)
        .map_err(|source| crate::shell::spawn(&submit, source))?;
    let verdict = serde_json::from_slice::<Verdict>(&out.stdout);
    let status = verdict.as_ref().ok().and_then(|verdict| verdict.status.as_deref());
    if status == Some("Accepted") && out.status.success() {
        return Ok(());
    }
    if let Some(id) = verdict.as_ref().ok().and_then(|verdict| verdict.id.as_deref()) {
        report_cleanup(
            "fetching the notary service's log",
            sh.run(Command::new("xcrun").args(["notarytool", "log", id]).args(&login.0)),
        );
    }
    let failed = format!(
        "notarization failed: status {}, notarytool {}",
        status.unwrap_or("unknown"),
        out.status
    );
    match verdict {
        Ok(_) => Err(failed.into()),
        Err(unread) => Err(Error::parse("notarytool's answer", unread)).context(failed),
    }
}

#[derive(serde::Deserialize)]
struct Verdict {
    id: Option<String>,
    status: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shell::fake::{Call, Fake, scratch};

    #[test]
    fn the_api_key_signs_in_where_its_file_is_and_the_profile_otherwise() {
        let home = scratch("notary-login");
        let named = || (Some("K1".to_string()), Some("I1".to_string()));
        assert!(Login::with_key(&home, (None, None)).is_none(), "no folder");
        assert!(Login::with_key(&home, named()).is_none(), "no file of that key");
        let keys = home.join(".appstoreconnect/private_keys");
        std::fs::create_dir_all(&keys).unwrap();
        let file = keys.join("AuthKey_K1.p8");
        std::fs::write(&file, "key").unwrap();
        assert!(Login::with_key(&home, (None, None)).is_none(), "no issuer");
        std::fs::write(home.join(".appstoreconnect/issuer_id"), "I1\n").unwrap();
        for variables in [(None, None), named()] {
            let login = Login::with_key(&home, variables).unwrap();
            let mut sh = Fake::new(|_: &Command, _: &Call| (0, String::new()));
            check_login(&mut sh, &login).unwrap();
            let key = file.display();
            assert_eq!(
                sh.commands,
                [format!("xcrun notarytool history --key {key} --key-id K1 --issuer I1")]
            );
        }
        std::fs::write(keys.join("AuthKey_K2.p8"), "key").unwrap();
        assert!(
            Login::with_key(&home, (None, None)).is_none(),
            "which of two keys is open"
        );
        assert!(Login::with_key(&home, named()).is_some());
        std::fs::remove_dir_all(home).unwrap();
    }

    #[test]
    fn the_notary_verdict_is_read_from_its_json() {
        let json = r#"{"id":"2b1c-77","message":"Processing \"complete\"","status":"Invalid"}"#;
        let verdict: Verdict = serde_json::from_str(json).unwrap();
        assert_eq!(verdict.status.as_deref(), Some("Invalid"));
        assert_eq!(verdict.id.as_deref(), Some("2b1c-77"));
        let bare: Verdict = serde_json::from_str("{}").unwrap();
        assert!(bare.id.is_none() && bare.status.is_none());

        let mut garbled = Fake::new(|_: &Command, _: &Call| (1, "Error: no network".into()));
        let failed = notarize(&mut garbled, &Login::profile(), Path::new("/x/T.dmg")).unwrap_err();
        assert!(matches!(failed, Error::Context { .. }), "{failed}");
        assert!(
            failed.contains("status unknown") && failed.contains("notarytool's answer"),
            "{failed}"
        );
        assert_eq!(garbled.commands.len(), 1, "no id, no log to fetch");
    }
}
