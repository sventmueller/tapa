//! Profiles as the file gives them.

use crate::{Config, ProfileError};

fn config() -> Config {
    let (config, warnings) = Config::parse(
        r#"
        [[profile]]
        name = "Work"
        directory = "/work"
        env = { STAGE = "dev", A = "1" }
        [profile.font]
        size = 15

        [[profile]]
        name = "Prod"
        inherits = "Work"
        env = { STAGE = "prod" }
        [profile.theme]
        dark = "Red Alert"
        "#,
    );
    assert!(warnings.is_empty(), "{warnings:?}");
    config
}

#[test]
fn a_profile_takes_what_it_leaves_out_from_the_one_it_inherits() {
    let prod = config().profile("Prod").unwrap();
    assert_eq!(prod.directory, Some(std::path::PathBuf::from("/work")));
    assert_eq!(prod.env["STAGE"], "prod");
    assert_eq!(prod.env["A"], "1");
    assert_eq!(prod.font.unwrap().size, 15.0);
    assert_eq!(prod.theme.unwrap().dark, "Red Alert");
}

#[test]
fn the_default_profile_is_the_settings() {
    let config = config();
    let default = config.profile("Default").unwrap();
    assert_eq!(default.font, Some(config.font.clone()));
    assert_eq!(default.command, None);
}

#[test]
fn features_and_axes_are_read_from_their_short_forms() {
    let (config, warnings) = Config::parse(
        "version = 1\n[font]\nligatures = false\nfeatures = [\"ss01\", \"-calt\", \"cv05=2\", \"toolong\", \"x=y\"]\n\
         variations = { wght = 450, bad = 1 }\n",
    );
    assert!(warnings.is_empty(), "{warnings:?}");
    assert_eq!(
        config.font.feature_settings(),
        vec![
            ("ss01".into(), 1),
            ("calt".into(), 0),
            ("cv05".into(), 2),
            ("liga".into(), 0)
        ]
    );
    assert_eq!(config.font.variation_settings(), vec![(0x7767_6874, 450.0)]);
}

#[test]
fn the_face_is_the_default_profiles() {
    let mut config = config();
    assert_eq!(config.face(), config.font);
    config.default_profile = "Prod".into();
    assert_eq!(config.face().size, 15.0);
}

#[test]
fn missing_and_circular_profiles_are_errors() {
    let mut config = config();
    assert_eq!(config.profile("Nope"), Err(ProfileError::Missing("Nope".into())));
    config.profiles[0].inherits = Some("Prod".into());
    assert!(matches!(config.profile("Prod"), Err(ProfileError::Circle(_))));
}
