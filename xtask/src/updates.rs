//! Sparkle (F75), the updater the release builds carry, and the update feed installed copies read.

use std::path::{Path, PathBuf};
use std::process::Command;

use term_product::{NAME, UPDATE_PUBLIC_KEY};

use crate::*;

/// Pinned by the checksum of its archive.
pub(crate) const SPARKLE_VERSION: &str = "2.11.1";

const SPARKLE_SHA256: &str = "d1ab0b72bb04127d1bc3c530a65521a69399149c772d18937e4b5a18a73ade98";

/// Sparkle's tools keep the private key under this service and account, the key Splat and Lowspeak sign with too.
const UPDATE_KEY_SERVICE: &str = "https://sparkle-project.org";
pub(crate) const UPDATE_KEY_ACCOUNT: &str = "ed25519";

pub(crate) struct Feed<'a> {
    pub(crate) url: &'a str,
    pub(crate) key: &'a str,
}

const DRY_RUN_UPDATE_KEY: &str = "DRY-RUN-NO-UPDATE-KEY";

const DRY_RUN_RELEASES: &str = "https://example.invalid/releases";

pub(crate) const FEED: &str = "appcast.xml";

/// Assumption A2.
const MINIMUM_SYSTEM: &str = "14.0";

pub(crate) fn releases(dry_run: bool) -> Result<&'static str, Error> {
    releases_of(term_product::RELEASES, dry_run)
}

fn releases_of(releases: &'static str, dry_run: bool) -> Result<&'static str, Error> {
    match (releases.is_empty(), dry_run) {
        (false, _) => Ok(releases),
        (true, true) => Ok(DRY_RUN_RELEASES),
        (true, false) => {
            Err("RELEASES in crates/term-product/src/lib.rs is empty: name where releases are downloaded".into())
        }
    }
}

/// The feed is a file of the newest release, so publishing a release publishes the update.
pub(crate) fn feed_url(releases: &str) -> String {
    format!("{releases}/latest/download/{FEED}")
}

/// Without spaces, which a download address would have to escape.
fn file_stem() -> String {
    NAME.replace(' ', "-")
}

pub(crate) fn image_name(version: &str, processor: Processor) -> String {
    image_file(version, processor.arch())
}

/// `image_name` with the architecture as text, for which the Cask has a placeholder.
pub(crate) fn image_file(version: &str, arch: &str) -> String {
    format!("{}-{version}-{arch}.dmg", file_stem())
}

/// The one disk image for both processors that the versions up to 1.0.35 have.
pub(crate) fn universal_image_name(version: &str) -> String {
    format!("{}-{version}.dmg", file_stem())
}

/// The newest release's image under a name without the version, which the README's download links stay on.
pub(crate) fn latest_image_name(processor: Processor) -> String {
    format!("{}-{}.dmg", file_stem(), processor.arch())
}

pub(crate) fn image_url(releases: &str, version: &str, processor: Processor) -> String {
    format!("{releases}/download/v{version}/{}", image_name(version, processor))
}

pub(crate) fn delta_name(from: &str, to: &str, processor: Processor) -> String {
    format!("{}-{from}-{to}-{}.delta", file_stem(), processor.arch())
}

pub(crate) fn delta_url(releases: &str, from: &str, to: &str, processor: Processor) -> String {
    format!("{releases}/download/v{to}/{}", delta_name(from, to, processor))
}

/// The processor and the version a delta to `version` named `file` starts from, if `file` is one.
pub(crate) fn delta_source<'a>(file: &'a str, version: &str) -> Option<(Processor, &'a str)> {
    let rest = file.strip_prefix(&format!("{}-", file_stem()))?;
    Processor::ALL.into_iter().find_map(|processor| {
        let from = rest.strip_suffix(&format!("-{version}-{}.delta", processor.arch()))?;
        crate::is_version(from).then_some((processor, from))
    })
}

/// A placeholder for the signature, which a deploy refuses, and the real length.
pub(crate) fn unsigned(file: &Path) -> Result<String, Error> {
    let length = files::metadata(file)?.len();
    Ok(format!(
        "sparkle:edSignature=\"DRY-RUN-NOT-SIGNED\" length=\"{length}\""
    ))
}

pub(crate) fn sparkle(sh: &mut dyn Shell) -> Result<PathBuf, Error> {
    sparkle_in(sh, &tools())
}

fn tools() -> PathBuf {
    home().join(".cache/tapa-tools")
}

fn sparkle_in(sh: &mut dyn Shell, target: &Path) -> Result<PathBuf, Error> {
    let dir = target.join(format!("sparkle-{SPARKLE_VERSION}"));
    if dir.join("Sparkle.framework").exists() {
        return Ok(dir);
    }
    files::create_dir_all(target)?;
    let archive = target.join(format!("Sparkle-{SPARKLE_VERSION}.tar.xz"));
    let url = format!(
        "https://github.com/sparkle-project/Sparkle/releases/download/{SPARKLE_VERSION}/Sparkle-{SPARKLE_VERSION}.tar.xz"
    );
    sh.run(
        Command::new("curl")
            .args(["-fsSL", "--proto", "=https", "--proto-redir", "=https", "-o"])
            .arg(&archive)
            .arg(&url),
    )?;
    let actual = sha256(sh, &archive)?;
    if actual != SPARKLE_SHA256 {
        files::remove_file(&archive)?;
        return Err(format!("{url} has checksum {actual}, expected {SPARKLE_SHA256}").into());
    }
    let unpacking = target.join(format!("sparkle-{SPARKLE_VERSION}.partial"));
    if unpacking.exists() {
        files::remove_dir_all(&unpacking)?;
    }
    files::create_dir_all(&unpacking)?;
    sh.run(Command::new("tar").arg("-xf").arg(&archive).arg("-C").arg(&unpacking))?;
    files::rename(&unpacking, &dir)?;
    files::remove_file(&archive)?;
    Ok(dir)
}

pub(crate) fn framework(app: &Path) -> PathBuf {
    app.join("Contents/Frameworks/Sparkle.framework")
}

pub(crate) fn sparkle_programs(app: &Path) -> Vec<PathBuf> {
    let code = framework(app).join("Versions/B");
    vec![
        code.join("Sparkle"),
        code.join("Autoupdate"),
        code.join("Updater.app/Contents/MacOS/Updater"),
    ]
}

/// Innermost first, the order signing must take instead of `--deep`.
pub(crate) fn nested_code(app: &Path) -> Vec<PathBuf> {
    let framework = framework(app);
    if !framework.exists() {
        return Vec::new();
    }
    let code = framework.join("Versions/B");
    vec![code.join("Autoupdate"), code.join("Updater.app"), framework]
}

/// With the code for `processor` alone, or for both without one.
pub(crate) fn embed_sparkle(
    sh: &mut dyn Shell,
    app: &Path,
    sparkle: &Path,
    processor: Option<Processor>,
) -> Result<(), Error> {
    let framework = framework(app);
    files::create_dir_all(framework.parent().ok_or("no Frameworks folder")?)?;
    sh.run(
        Command::new("ditto")
            .arg(sparkle.join("Sparkle.framework"))
            .arg(&framework),
    )?;
    // Only a sandboxed app needs Sparkle's XPC services, and the terminal has no sandbox.
    files::remove_dir_all(framework.join("Versions/B/XPCServices"))?;
    files::remove_file(framework.join("XPCServices"))?;
    if let Some(processor) = processor {
        for program in sparkle_programs(app) {
            sh.run(
                Command::new("lipo")
                    .arg(&program)
                    .args(["-thin", processor.arch(), "-output"])
                    .arg(&program),
            )?;
        }
    }
    let license = sparkle.join("LICENSE");
    if license.exists() {
        files::copy(license, app.join("Contents/Resources/LICENSE-sparkle"))?;
    }
    Ok(())
}

/// None without a feed, and the app then starts no updater.
pub(crate) fn info_plist_keys(feed: Option<&Feed>) -> String {
    feed.map_or_else(String::new, |Feed { url, key }| {
        format!(
            "\t<key>SUFeedURL</key>\n\t<string>{url}</string>\n\t<key>SUPublicEDKey</key>\n\t<string>{key}</string>\n"
        )
    })
}

/// Asks only for the item's attributes, which needs no permission, so no dialog comes up.
pub(crate) fn update_key_present(sh: &mut dyn Shell) -> bool {
    sh.status(
        Command::new("security")
            .args([
                "find-generic-password",
                "-s",
                UPDATE_KEY_SERVICE,
                "-a",
                UPDATE_KEY_ACCOUNT,
            ])
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null()),
    )
    .is_ok_and(|status| status.success())
}

pub(crate) fn generate_keys(target: &Path) -> PathBuf {
    target.join(format!("sparkle-{SPARKLE_VERSION}/bin/generate_keys"))
}

pub(crate) fn missing_key(present: bool) -> String {
    let tool = generate_keys(&tools()).display().to_string();
    let copy = format!(
        "put the public key it prints into UPDATE_PUBLIC_KEY in crates/term-product/src/lib.rs (`{tool} -p --account \
         {UPDATE_KEY_ACCOUNT}` prints it again)"
    );
    if present {
        format!("UPDATE_PUBLIC_KEY is empty: {copy}")
    } else {
        format!(
            "no update signing key under the keychain account {UPDATE_KEY_ACCOUNT}: import the one Splat and Lowspeak \
             sign with from its backup (`{tool} --account {UPDATE_KEY_ACCOUNT} -f <file>`), then {copy}"
        )
    }
}

/// macOS may ask once whether this copy of `generate_keys` may read the private half.
pub(crate) fn update_key(sh: &mut dyn Shell, dry_run: bool) -> Result<&'static str, Error> {
    update_key_of(sh, dry_run, UPDATE_PUBLIC_KEY, &tools())
}

fn update_key_of(
    sh: &mut dyn Shell,
    dry_run: bool,
    public: &'static str,
    target: &Path,
) -> Result<&'static str, Error> {
    if dry_run {
        return Ok(if public.is_empty() { DRY_RUN_UPDATE_KEY } else { public });
    }
    let present = update_key_present(sh);
    if !present || public.is_empty() {
        return Err(missing_key(present).into());
    }
    sparkle_in(sh, target)?;
    let key = sh.stdout(Command::new(generate_keys(target)).args(["-p", "--account", UPDATE_KEY_ACCOUNT]))?;
    if key.trim() != public {
        return Err(format!(
            "the keychain's update signing key {} under {UPDATE_KEY_ACCOUNT} is not UPDATE_PUBLIC_KEY {public}",
            key.trim()
        )
        .into());
    }
    Ok(public)
}

pub(crate) fn sign_update(sh: &mut dyn Shell, sparkle: &Path, image: &Path) -> Result<String, Error> {
    let tool = sparkle.join("bin/sign_update");
    sh.stdout(Command::new(tool).args(["--account", UPDATE_KEY_ACCOUNT]).arg(image))
}

pub(crate) struct Entry<'a> {
    pub(crate) version: &'a str,
    /// The release date as RFC 822 wants it.
    pub(crate) date: &'a str,
    /// English first, as Markdown.
    pub(crate) notes: &'a [(String, String)],
    pub(crate) downloads: &'a [Download<'a>],
}

/// What the feed offers the Macs with one processor.
#[derive(Clone)]
pub(crate) struct Download<'a> {
    pub(crate) processor: Processor,
    pub(crate) url: String,
    /// The `sparkle:edSignature` and `length` attributes `sign_update` printed for the image.
    pub(crate) signature: &'a str,
    pub(crate) deltas: Vec<DeltaEntry<'a>>,
}

#[derive(Clone)]
pub(crate) struct DeltaEntry<'a> {
    /// The version it patches, as installed copies of it report it.
    pub(crate) from: &'a str,
    pub(crate) url: String,
    /// The `sparkle:edSignature` and `length` attributes `sign_update` printed for it.
    pub(crate) signature: &'a str,
}

fn check_signature(signature: &str) -> Result<(), Error> {
    if !signature.starts_with("sparkle:edSignature=\"") || !signature.contains(" length=\"") {
        return Err(format!("sign_update printed {signature:?}").into());
    }
    Ok(())
}

/// What `sparkle:hardwareRequirements` says of an item only Macs with Apple Silicon may take; Sparkle knows no
/// requirement for Intel.
pub(crate) const APPLE_SILICON_ONLY: &str = "arm64";

/// Sparkle takes the first item of the newest version whose requirements the Mac meets, so the one for Apple Silicon
/// comes first and the one for Intel, open to every Mac, after it. It prefers a delta update that starts from the
/// installed version and shows the notes in the language macOS picks for the app.
pub(crate) fn appcast(entry: &Entry) -> Result<String, Error> {
    let mut downloads: Vec<&Download> = entry.downloads.iter().collect();
    downloads.sort_by_key(|download| download.processor);
    if !downloads.iter().map(|download| download.processor).eq(Processor::ALL) {
        return Err("the update feed needs exactly one download for each processor".into());
    }
    let descriptions = descriptions(entry.notes)?;
    let items = downloads
        .into_iter()
        .map(|download| item(entry, download, &descriptions))
        .collect::<Result<String, Error>>()?;
    Ok(format!(
        r#"<?xml version="1.0" encoding="utf-8"?>
<rss version="2.0" xmlns:sparkle="http://www.andymatuschak.org/xml-namespaces/sparkle">
  <channel>
    <title>{NAME}</title>
{items}  </channel>
</rss>
"#
    ))
}

fn descriptions(notes: &[(String, String)]) -> Result<String, Error> {
    let mut descriptions = String::new();
    for (language, text) in notes {
        if text.contains("]]>") {
            return Err(format!("the {language} notes contain ]]>, which would end the feed's text early").into());
        }
        descriptions.push_str(&format!(
            "      <description sparkle:format=\"markdown\" xml:lang=\"{language}\"><![CDATA[{}]]></description>\n",
            text.trim_end()
        ));
    }
    Ok(descriptions)
}

fn item(entry: &Entry, download: &Download, descriptions: &str) -> Result<String, Error> {
    let (url, signature) = (&download.url, download.signature);
    check_signature(signature)?;
    let mut deltas = String::new();
    if !download.deltas.is_empty() {
        deltas.push_str("      <sparkle:deltas>\n");
        for delta in &download.deltas {
            check_signature(delta.signature)?;
            deltas.push_str(&format!(
                "        <enclosure url=\"{}\" sparkle:deltaFrom=\"{}\" {} type=\"application/octet-stream\"/>\n",
                delta.url, delta.from, delta.signature
            ));
        }
        deltas.push_str("      </sparkle:deltas>\n");
    }
    let requirement = match download.processor {
        Processor::AppleSilicon => {
            format!("      <sparkle:hardwareRequirements>{APPLE_SILICON_ONLY}</sparkle:hardwareRequirements>\n")
        }
        Processor::Intel => String::new(),
    };
    let (version, date) = (entry.version, entry.date);
    Ok(format!(
        r#"    <item>
      <title>{NAME} {version}</title>
      <pubDate>{date}</pubDate>
      <sparkle:version>{version}</sparkle:version>
      <sparkle:shortVersionString>{version}</sparkle:shortVersionString>
      <sparkle:minimumSystemVersion>{MINIMUM_SYSTEM}</sparkle:minimumSystemVersion>
{requirement}{descriptions}      <enclosure url="{url}" {signature} type="application/octet-stream"/>
{deltas}    </item>
"#
    ))
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Enclosure {
    pub(crate) url: String,
    pub(crate) length: String,
    pub(crate) signature: String,
    /// None for the disk image.
    pub(crate) delta_from: Option<String>,
}

const SPARKLE_NAMESPACE: &str = "http://www.andymatuschak.org/xml-namespaces/sparkle";

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Offered {
    pub(crate) version: String,
    pub(crate) notes: Vec<(String, String)>,
    /// In the feed's order; up to 1.0.35 one for both processors.
    pub(crate) items: Vec<Item>,
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Item {
    pub(crate) hardware: Option<String>,
    pub(crate) enclosures: Vec<Enclosure>,
}

pub(crate) fn offered(feed: &str) -> Result<Offered, Error> {
    let document = roxmltree::Document::parse(feed).map_err(|e| Error::parse("the update feed", e))?;
    let mut release: Option<Offered> = None;
    for node in document.descendants().filter(|node| node.has_tag_name("item")) {
        let version = sparkle_text(node, "version").ok_or("the update feed names no sparkle:version")?;
        let item = Item {
            hardware: sparkle_text(node, "hardwareRequirements"),
            enclosures: enclosures(node)?,
        };
        match &mut release {
            None => {
                release = Some(Offered {
                    version,
                    notes: notes(node),
                    items: vec![item],
                });
            }
            Some(release) if release.version == version => release.items.push(item),
            Some(release) => {
                return Err(format!("the update feed offers {} and {version}", release.version).into());
            }
        }
    }
    release.ok_or_else(|| "the update feed offers no release".into())
}

fn sparkle_text(item: roxmltree::Node, name: &str) -> Option<String> {
    item.children()
        .find(|node| node.has_tag_name((SPARKLE_NAMESPACE, name)))
        .and_then(|node| node.text())
        .map(|text| text.trim().to_string())
}

fn notes(item: roxmltree::Node) -> Vec<(String, String)> {
    item.children()
        .filter(|node| node.has_tag_name("description"))
        .map(|node| {
            let language = node.attribute((roxmltree::NS_XML_URI, "lang")).unwrap_or_default();
            (language.to_string(), node.text().unwrap_or_default().to_string())
        })
        .collect()
}

fn enclosures(item: roxmltree::Node) -> Result<Vec<Enclosure>, Error> {
    item.descendants()
        .filter(|node| node.has_tag_name("enclosure"))
        .map(|node| {
            let required = |name: &str| {
                node.attribute(name)
                    .map(str::to_string)
                    .ok_or_else(|| Error::from(format!("an enclosure of the update feed has no {name}")))
            };
            let sparkle = |name: &str| node.attribute((SPARKLE_NAMESPACE, name)).map(str::to_string);
            Ok(Enclosure {
                url: required("url")?,
                length: required("length")?,
                signature: sparkle("edSignature").unwrap_or_default(),
                delta_from: sparkle("deltaFrom"),
            })
        })
        .collect()
}

pub(crate) fn sha256(sh: &mut dyn Shell, path: &Path) -> Result<String, Error> {
    let listed = sh.stdout(Command::new("shasum").args(["-a", "256"]).arg(path))?;
    listed
        .split_whitespace()
        .next()
        .map(str::to_string)
        .ok_or_else(|| format!("no checksum for {}", path.display()).into())
}

#[cfg(test)]
#[path = "updates_tests.rs"]
mod tests;
