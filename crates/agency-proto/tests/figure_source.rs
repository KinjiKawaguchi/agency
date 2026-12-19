//! The source of a figure a team's runtime is handed is `manual` or `connector`: no name a connector was given is sent,
//! whatever it looks like (an address with no scheme, a host and a port, a key). All values here are made up.
use agency_proto::figures::source_name;
use agency_proto::observation::Source;

#[test]
fn no_address_or_key_is_shown_as_a_source() {
    let names = [
        "hooks.example.com/services/T0AAAA/B0BBBB/x1y2z3w4v5u6t7s8",
        "metrics.internal.example:9090",
        "https:/example.com/x",
        "ghp_A1b2C3d4E5f6G7h8I9j0K1l2M3n4O5p6Q7r8",
        "sk-live-4f9a8b7c6d5e4f3a2b1c0d9e8f7a6b5c",
    ];
    for name in names {
        let shown = source_name(&Source::Connector { name: name.into() });
        assert_eq!(shown, "connector", "{name}");
    }
}
