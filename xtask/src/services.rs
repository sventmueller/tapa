//! The app's XPC services in `Contents/XPCServices`, each signed before the app with entitlements of its own (E22).

use std::path::{Path, PathBuf};

use crate::Error;

pub(crate) struct Service {
    pub(crate) name: &'static str,
    pub(crate) program: &'static str,
    pub(crate) entitlements: &'static [&'static str],
}

/// The decoder reads untrusted pictures in the App Sandbox, which the app itself never takes, as its shells would
/// inherit it.
pub(crate) const SERVICES: &[Service] = &[Service {
    // splat_decoder looks it up as the app's identifier with `.decoder`.
    name: "Decoder",
    program: "term-decoder",
    entitlements: &["com.apple.security.app-sandbox"],
}];

const PLIST_HEAD: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
"#;

impl Service {
    pub(crate) fn bundle(&self, app: &Path) -> PathBuf {
        app.join("Contents/XPCServices").join(format!("{}.xpc", self.name))
    }

    pub(crate) fn executable(&self, app: &Path) -> PathBuf {
        self.bundle(app).join("Contents/MacOS").join(self.program)
    }

    /// So that each build reaches its own service.
    pub(crate) fn bundle_id(&self, app_id: &str) -> String {
        format!("{app_id}.{}", self.name.to_lowercase())
    }

    pub(crate) fn info_plist(&self, app_id: &str, version: &str, minimum_system: &str) -> String {
        let (name, program, bundle_id) = (self.name, self.program, self.bundle_id(app_id));
        format!(
            r#"{PLIST_HEAD}<dict>
	<key>CFBundleDevelopmentRegion</key>
	<string>en</string>
	<key>CFBundleExecutable</key>
	<string>{program}</string>
	<key>CFBundleIdentifier</key>
	<string>{bundle_id}</string>
	<key>CFBundleInfoDictionaryVersion</key>
	<string>6.0</string>
	<key>CFBundleName</key>
	<string>{name}</string>
	<key>CFBundlePackageType</key>
	<string>XPC!</string>
	<key>CFBundleShortVersionString</key>
	<string>{version}</string>
	<key>CFBundleVersion</key>
	<string>{version}</string>
	<key>LSMinimumSystemVersion</key>
	<string>{minimum_system}</string>
	<key>XPCService</key>
	<dict>
		<key>ServiceType</key>
		<string>Application</string>
	</dict>
</dict>
</plist>
"#
        )
    }

    pub(crate) fn entitlements_plist(&self) -> String {
        let keys: String = self
            .entitlements
            .iter()
            .map(|key| format!("\t<key>{key}</key>\n\t<true/>\n"))
            .collect();
        format!("{PLIST_HEAD}<dict>\n{keys}</dict>\n</plist>\n")
    }

    pub(crate) fn write_entitlements(&self, folder: &Path) -> Result<PathBuf, Error> {
        let file = folder.join(format!("{}.entitlements", self.program));
        crate::files::write(&file, self.entitlements_plist())?;
        Ok(file)
    }

    pub(crate) fn assemble(
        &self,
        sh: &mut dyn crate::Shell,
        app: &Path,
        program: &Path,
        app_id: &str,
        version: &str,
        minimum_system: &str,
    ) -> Result<(), Error> {
        let executable = self.executable(app);
        let folder = executable.parent().ok_or("no MacOS folder")?;
        crate::files::create_dir_all(folder)?;
        crate::files::copy(program, &executable)?;
        let plist = self.bundle(app).join("Contents/Info.plist");
        crate::files::write(&plist, self.info_plist(app_id, version, minimum_system))?;
        sh.run(std::process::Command::new("plutil").args(["-lint", "-s"]).arg(&plist))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_decoder_is_a_sandboxed_service_named_after_the_app_without_the_product() {
        let app = Path::new("/x/A.app");
        let service = &SERVICES[0];
        assert_eq!(
            service.executable(app),
            Path::new("/x/A.app/Contents/XPCServices/Decoder.xpc/Contents/MacOS/term-decoder")
        );
        assert_eq!(service.bundle_id("local.x.debug"), "local.x.debug.decoder");
        let plist = service.info_plist(term_product::BUNDLE_ID, "1.2.3", "14.0");
        assert!(plist.contains("<string>XPC!</string>"));
        assert!(!plist.to_lowercase().contains(&term_product::NAME.to_lowercase()));
        assert!(service.entitlements_plist().contains("com.apple.security.app-sandbox"));
    }
}
