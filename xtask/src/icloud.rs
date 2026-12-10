//! The iCloud the iPhone companion reads: a bundle may use the CloudKit container only with a provisioning profile
//! that grants it, from the developer portal, and the entitlements that profile allows. Without the profile the app
//! is signed as before and leaves iCloud alone.

use std::path::{Path, PathBuf};

use term_product::{ICLOUD_CONTAINER, TEAM_ID};

use crate::*;

/// The profile the developer portal issued for the debug build (`Apple Development`, the Macs registered there) or
/// for the distributed app (`Developer ID`, every Mac).
pub(crate) fn profile(release: bool) -> PathBuf {
    let name = if release { "release" } else { "debug" };
    root().join(format!("assets/provisioning/{name}.provisionprofile"))
}

/// What a signature grants the app of iCloud: the profile it embeds and the CloudKit environment, which must be the
/// iPhone app's for the two to see each other's records.
pub(crate) struct Grant {
    profile: PathBuf,
    production: bool,
}

impl Grant {
    /// The grant of the release or the debug build, when its profile is there.
    pub(crate) fn of(release: bool) -> Option<Grant> {
        let profile = profile(release);
        profile.is_file().then_some(Grant {
            profile,
            production: release,
        })
    }

    /// Puts the profile into `app`, which must happen before the app is signed.
    pub(crate) fn embed(&self, app: &Path) -> Result<(), Error> {
        files::copy(&self.profile, app.join("Contents/embedded.provisionprofile")).map(drop)
    }

    /// The app's entitlements `flags` with those of iCloud and its pushes for `bundle_id`.
    pub(crate) fn entitlements(&self, flags: &str, bundle_id: &str) -> String {
        let (environment, push) = if self.production {
            ("Production", "production")
        } else {
            ("Development", "development")
        };
        format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \
             \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n<plist version=\"1.0\">\n<dict>\n{flags}\
             \t<key>com.apple.application-identifier</key>\n\t<string>{TEAM_ID}.{bundle_id}</string>\n\
             \t<key>com.apple.developer.team-identifier</key>\n\t<string>{TEAM_ID}</string>\n\
             \t<key>com.apple.developer.icloud-container-identifiers</key>\n\t<array>\n\t\t<string>{ICLOUD_CONTAINER}</string>\n\t</array>\n\
             \t<key>com.apple.developer.icloud-services</key>\n\t<array>\n\t\t<string>CloudKit</string>\n\t</array>\n\
             \t<key>com.apple.developer.icloud-container-environment</key>\n\t<string>{environment}</string>\n\
             \t<key>com.apple.developer.aps-environment</key>\n\t<string>{push}</string>\n\
             </dict>\n</plist>\n"
        )
    }
}

/// The hash of the only Apple Development identity in the login keychain, the certificate a debug profile names.
pub(crate) fn development_identity(sh: &mut dyn Shell) -> Result<String, Error> {
    let listed =
        sh.stdout(std::process::Command::new("security").args(["find-identity", "-v", "-p", "codesigning"]))?;
    let found: Vec<&str> = listed
        .lines()
        .filter(|line| line.contains("\"Apple Development:"))
        .filter_map(|line| line.split_whitespace().nth(1))
        .collect();
    match found.as_slice() {
        [hash] => Ok((*hash).to_string()),
        [] => Err("no Apple Development certificate in the keychain".into()),
        _ => Err("more than one Apple Development certificate in the keychain".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_entitlements_name_the_container_and_the_environment() {
        let grant = Grant {
            profile: PathBuf::from("p"),
            production: false,
        };
        let text = grant.entitlements("\t<key>flag</key>\n\t<true/>\n", "id.debug");
        assert!(text.contains("<key>flag</key>"));
        assert!(text.contains(&format!("<string>{TEAM_ID}.id.debug</string>")));
        assert!(text.contains(&format!("<string>{ICLOUD_CONTAINER}</string>")));
        assert!(text.contains("<string>Development</string>") && text.contains("<string>development</string>"));
        let release = Grant {
            production: true,
            ..grant
        };
        assert!(release.entitlements("", "id").contains("<string>Production</string>"));
    }

    #[test]
    fn the_development_identity_is_the_only_one() {
        let listed =
            "  1) 1111 \"Apple Development: Someone (TEAM)\"\n  2) 2222 \"Developer ID Application: Someone (TEAM)\"\n";
        let mut sh = crate::shell::fake::Fake::new(|_: &std::process::Command, _: &crate::shell::fake::Call| {
            (0, listed.to_string())
        });
        assert_eq!(development_identity(&mut sh).unwrap(), "1111");
    }
}
