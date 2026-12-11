use ide_session::accounts::{Harness, Kind, OWN};
use objc2::MainThreadMarker;

use crate::agent::accounts;

use super::{Test, test};

pub(super) fn tests() -> Vec<Test> {
    vec![test!(
        an_account_is_added_chosen_renamed_and_removed_back_to_the_own_one
    )]
}

fn an_account_is_added_chosen_renamed_and_removed_back_to_the_own_one(_mtm: MainThreadMarker) {
    let own = accounts::active(Harness::Codex);
    assert!(own.is_own(), "without a choice the own login runs");
    assert!(accounts::chosen_for(&own).is_none());
    let work = accounts::add(Harness::Codex, "  Work ", Kind::Login, None).expect("a login account");
    assert_eq!(work.name, "Work");
    accounts::activate(Harness::Codex, &work.id);
    assert_eq!(accounts::active(Harness::Codex).id, work.id);
    assert_eq!(
        accounts::active(Harness::Claude).id,
        OWN,
        "each agent keeps its own choice"
    );
    let chosen = accounts::chosen_for(&work).expect("a session runs with the chosen account");
    assert_eq!(chosen.accounts, accounts::folder(Harness::Codex));
    assert!(chosen.key.is_none(), "a login has no key");
    accounts::rename(Harness::Codex, &work.id, "Client");
    accounts::rename(Harness::Codex, OWN, "Private");
    let names: Vec<String> = accounts::all(Harness::Codex).into_iter().map(|a| a.name).collect();
    assert_eq!(names, ["Private", "Client"], "the own account first, kept once named");
    accounts::remove(Harness::Codex, OWN);
    assert_eq!(accounts::all(Harness::Codex).len(), 2, "the own account stays");
    accounts::remove(Harness::Codex, &work.id);
    assert_eq!(
        accounts::active(Harness::Codex).id,
        OWN,
        "the choice falls back to the own login"
    );
    assert_eq!(accounts::all(Harness::Codex).len(), 1);
}
