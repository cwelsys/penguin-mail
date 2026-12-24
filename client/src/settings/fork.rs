//! The fork's own settings tests, apart from upstream's so the two merge.

use super::{Change, Settings};

#[test]
fn hidden_mailboxes_are_remembered_without_refreshing_mail() {
    let mut settings: Settings = toml::from_str("").unwrap();
    assert!(settings.show_mailboxes);
    assert!(Change::ShowMailboxes(false).apply(&mut settings).is_empty());
    let saved: Settings = toml::from_str(&toml::to_string(&settings).unwrap()).unwrap();
    assert!(!saved.show_mailboxes);
}
