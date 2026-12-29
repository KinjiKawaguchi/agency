mod support;

use desktop_client::{About, ClientIdentity, Compatibility, Error, MAX_CAPABILITIES, Platform};
use serde_json::json;
use support::{ABOUT, FixtureTransport, changed};

#[test]
fn identity_uses_the_build_platform_and_documented_release_grammar() {
    let platform = if cfg!(target_os = "windows") {
        "windows"
    } else {
        "linux"
    };
    let app = ClientIdentity::current("999999.2.3", Some(u64::MAX)).unwrap();
    assert_eq!(
        app.header(),
        format!("{platform}/999999.2.3 (18446744073709551615)")
    );
    assert!(app.header().len() <= 64);
    assert_eq!(
        ClientIdentity::current("0.1.0", None).unwrap().header(),
        format!("{platform}/0.1.0")
    );
    for invalid in [
        "",
        "1.2",
        "1.2.3.4",
        "1.2.3-beta",
        "1234567.0.0",
        "1.-2.3",
        "1.2.3\r\n",
        "１.2.3",
    ] {
        assert_eq!(
            ClientIdentity::current(invalid, None),
            Err(Error::InvalidIdentity)
        );
    }
}

#[test]
fn every_call_has_the_actual_app_identity_and_discovery_is_first() {
    let fixture = FixtureTransport::new();
    fixture.client().inbox().unwrap();
    let paths: Vec<_> = fixture
        .calls()
        .into_iter()
        .map(|(path, header)| {
            assert_eq!(
                header,
                ClientIdentity::current("0.1.0", Some(7)).unwrap().header()
            );
            path
        })
        .collect();
    let log = "/api/decisions?limit=200";
    assert_eq!(paths, ["/api/about", "/api/me", log, support::TEAM_PATH]);
}

#[test]
fn both_desktop_floors_are_numeric_and_only_the_matching_platform_counts() {
    let body = changed(ABOUT, |value| {
        value["oldestApp"] = json!({"windows":"0.2.0", "linux":"0.0.9"})
    });
    let about = About::read(body.as_bytes()).unwrap();
    assert_eq!(
        about.check_for(Platform::Windows, "0.1.0"),
        Compatibility::UpdateApp
    );
    assert_eq!(
        about.check_for(Platform::Linux, "0.1.0"),
        Compatibility::Compatible
    );
    for (own, floor, expected) in [
        ("1.2.0", "1.2", Compatibility::Compatible),
        ("1.2.3", "1.2.3", Compatibility::Compatible),
        ("1.10.0", "1.9.0", Compatibility::Compatible),
        ("1.9.0", "1.10.0", Compatibility::UpdateApp),
        ("0.1.0", "future", Compatibility::Compatible),
        ("0.1.0", "1..2", Compatibility::Compatible),
    ] {
        let body = changed(ABOUT, |value| value["oldestApp"] = json!({"linux":floor}));
        assert_eq!(
            About::read(body.as_bytes())
                .unwrap()
                .check_for(Platform::Linux, own),
            expected
        );
    }
}

#[test]
fn api_range_is_checked_before_platform_floor_and_stops_inbox_reads() {
    for (oldest, current, expected) in [(2, 2, Error::UpdateApp), (0, 0, Error::UpdateNode)] {
        let body = changed(ABOUT, |value| {
            value["contracts"]["clientApi"] = json!({"current":current,"oldest":oldest});
            value["oldestApp"] = json!({"windows":"9.0.0", "linux":"9.0.0"});
        });
        let fixture = FixtureTransport::new().with("/api/about", 200, body);
        assert_eq!(fixture.client().inbox().unwrap_err(), expected);
        assert_eq!(fixture.calls().len(), 1, "no incompatible inbox read");
    }
}

#[test]
fn below_the_app_floor_stops_before_me_and_team_reads() {
    let body = changed(ABOUT, |value| {
        value["oldestApp"] = json!({"windows":"0.2.0", "linux":"0.2.0"})
    });
    let fixture = FixtureTransport::new().with("/api/about", 200, body);
    assert_eq!(fixture.client().inbox().unwrap_err(), Error::UpdateApp);
    assert_eq!(fixture.calls().len(), 1);
}

#[test]
fn an_api_floor_alone_requires_the_app_update() {
    let body = changed(ABOUT, |value| {
        value["contracts"]["clientApi"] = json!({"current":2,"oldest":2})
    });
    let fixture = FixtureTransport::new().with("/api/about", 200, body);
    assert_eq!(fixture.client().inbox().unwrap_err(), Error::UpdateApp);
    assert_eq!(fixture.calls().len(), 1);
}

#[test]
fn absent_and_unknown_discovery_fields_never_invent_an_update_requirement() {
    FixtureTransport::new()
        .with("/api/about", 404, "")
        .client()
        .inbox()
        .unwrap();
    for range in [json!(null), json!("future"), json!({"current":1})] {
        let body = changed(ABOUT, |value| value["contracts"]["clientApi"] = range);
        FixtureTransport::new()
            .with("/api/about", 200, body)
            .client()
            .inbox()
            .unwrap();
    }
    let body = changed(ABOUT, |value| {
        value["future"] = json!({"range":2});
        value["oldestApp"] = json!({"ios":"99.0.0", "android":"99.0.0"});
    });
    FixtureTransport::new()
        .with("/api/about", 200, body)
        .client()
        .inbox()
        .unwrap();
}

#[test]
fn failed_admission_invalid_json_and_server_errors_are_not_missing_discovery() {
    for (status, body, expected) in [
        (401, "private response", Error::SignInNotTaken),
        (403, "private response", Error::NotAdmitted),
        (302, "", Error::Redirect),
        (500, "private response", Error::Rejected(500)),
        (200, "not json", Error::InvalidResponse),
        (200, "[]", Error::InvalidResponse),
        (200, "{}", Error::InvalidResponse),
        (200, "{\"capabilities\":null}", Error::InvalidResponse),
    ] {
        let fixture = FixtureTransport::new().with("/api/about", status, body);
        let error = fixture.client().inbox().unwrap_err();
        assert_eq!(error, expected);
        assert!(!error.to_string().contains("private response"));
        assert_eq!(fixture.calls().len(), 1);
    }
}

#[test]
fn unknown_capability_names_are_kept_and_an_understood_api_floor_wins() {
    let body = changed(ABOUT, |value| {
        // In place of the last one, so that the list keeps the length of the sample's.
        let capabilities = value["capabilities"].as_array_mut().unwrap();
        capabilities.pop();
        capabilities.push(json!("future"));
        value["contracts"]["clientApi"] = json!({"oldest":2,"current":1});
    });
    let about = About::read(body.as_bytes()).unwrap();
    assert!(about.has_capability("future"));
    assert_eq!(
        about.check_for(Platform::Linux, "0.1.0"),
        Compatibility::UpdateApp
    );
}

#[test]
fn a_node_that_lists_many_capabilities_is_read_and_one_past_the_bound_is_not() {
    let listing = |count: usize| {
        changed(ABOUT, |value| {
            value["capabilities"] = json!((0..count).map(|n| format!("c{n}")).collect::<Vec<_>>());
        })
    };
    let past_sixty_four = About::read(listing(65).as_bytes()).unwrap();
    assert!(
        past_sixty_four.has_capability("c64"),
        "the 65th name is read"
    );
    let about = About::read(listing(MAX_CAPABILITIES).as_bytes()).unwrap();
    assert!(about.has_capability("c0"));
    assert!(about.has_capability(&format!("c{}", MAX_CAPABILITIES - 1)));
    assert_eq!(
        About::read(listing(MAX_CAPABILITIES + 1).as_bytes()),
        Err(Error::InvalidResponse)
    );
}
