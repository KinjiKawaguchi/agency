use crate::pending_root::RootChange;
use agency_proto::{Custody, Id};

fn id(raw: &str) -> Id {
    Id::parse(raw).unwrap()
}

/// A held change is kept under the `kind` of every held change, its custodies as the definition writes them, and reads
/// back to the bytes it was written in.
#[test]
fn a_held_talk_change_is_kept_in_one_form() {
    let text =
        r#"{"kind":"setTalkCustody","by":"alice","team":"app","custody":["hardware","browser"]}"#;
    let change: RootChange = serde_json::from_str(text).unwrap();
    assert!(matches!(change, RootChange::Owner(_)), "{text}");
    assert_eq!(serde_json::to_string(&change).unwrap(), text);
}

#[test]
fn the_words_say_what_the_change_lets_write_and_name_the_team_quoted() {
    let browsers = [Custody::Hardware, Custody::Browser];
    assert_eq!(
        super::words(&id("app"), &browsers, None),
        r#"let browsers write to the agents of team "app""#
    );
    assert_eq!(
        super::words(&id("app"), &[Custody::Hardware], None),
        r#"let only the hardware write to the agents of team "app""#
    );
}
