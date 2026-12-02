use super::{Phase, discover};
use desktop_client::{
    ClientIdentity, Compatibility, Error, ReadResponse, ReadRoute, ReadTransport,
};
use desktop_words::Words;
use std::sync::{Arc, Mutex};

#[derive(Clone)]
struct Probe {
    status: u16,
    body: Vec<u8>,
    calls: Arc<Mutex<Vec<(ReadRoute, ClientIdentity)>>>,
}

impl Probe {
    fn new(status: u16, body: &[u8]) -> Self {
        Self {
            status,
            body: body.to_vec(),
            calls: Arc::default(),
        }
    }
}

impl ReadTransport for Probe {
    fn get(
        &self,
        route: &ReadRoute,
        identity: &ClientIdentity,
    ) -> desktop_client::Result<ReadResponse> {
        self.calls
            .lock()
            .unwrap()
            .push((route.clone(), identity.clone()));
        assert_eq!(
            route,
            &ReadRoute::About,
            "discovery does not read an account"
        );
        Ok(ReadResponse {
            status: self.status,
            body: self.body.clone(),
        })
    }
}

#[test]
fn discovery_uses_the_binary_version_and_only_the_about_route() {
    let probe = Probe::new(
        200,
        include_bytes!("../../../../testdata/about.sample.json"),
    );
    assert!(discover(probe.clone()).unwrap().is_some());
    let calls = probe.calls.lock().unwrap();
    assert_eq!(calls.len(), 1);
    assert_eq!(calls[0].0, ReadRoute::About);
    assert_eq!(calls[0].1.version(), env!("CARGO_PKG_VERSION"));
    let platform = if cfg!(target_os = "windows") {
        "windows"
    } else {
        "linux"
    };
    assert_eq!(
        calls[0].1.header(),
        format!("{platform}/{}", env!("CARGO_PKG_VERSION"))
    );
}

#[test]
fn discovery_checks_the_matching_platform_floor_and_api_range() {
    let platform = if cfg!(target_os = "windows") {
        "windows"
    } else {
        "linux"
    };
    let other = if platform == "windows" {
        "linux"
    } else {
        "windows"
    };
    for (name, expected) in [
        (platform, Compatibility::UpdateApp),
        (other, Compatibility::Compatible),
    ] {
        let body = format!(r#"{{"capabilities":[],"oldestApp":{{"{name}":"999999.0.0"}}}}"#);
        assert_eq!(
            discover(Probe::new(200, body.as_bytes())),
            Ok(Some(expected))
        );
    }
    for (oldest, current, expected) in [
        (2, 2, Compatibility::UpdateApp),
        (0, 0, Compatibility::UpdateNode),
    ] {
        let body = format!(
            r#"{{"capabilities":[],"contracts":{{"clientApi":{{"oldest":{oldest},"current":{current}}}}}}}"#
        );
        assert_eq!(
            discover(Probe::new(200, body.as_bytes())),
            Ok(Some(expected))
        );
    }
}

#[test]
fn absent_discovery_is_unreported_and_a_failed_read_never_becomes_compatible() {
    assert_eq!(discover(Probe::new(404, b"")), Ok(None));
    assert_eq!(Phase::from_result(Ok(None)), Phase::Unreported);
    for (status, body) in [(200, &b"not json"[..]), (403, &b""[..]), (503, &b""[..])] {
        assert_eq!(
            Phase::from_result(discover(Probe::new(status, body))),
            Phase::Failed
        );
    }
    assert_eq!(Phase::from_result(Err(Error::Transport)), Phase::Failed);
    assert_eq!(
        Phase::from_result(Ok(Some(Compatibility::UpdateApp))),
        Phase::UpdateApp
    );
    assert_eq!(
        Phase::from_result(Ok(Some(Compatibility::UpdateNode))),
        Phase::UpdateNode
    );
    assert_eq!(
        Phase::from_result(Ok(Some(Compatibility::Compatible))),
        Phase::Compatible
    );
}

#[test]
fn notices_distinguish_checking_failure_updates_and_unreported_compatibility() {
    for (phase, english, japanese) in [
        (
            Phase::Checking,
            "Checking the home node…",
            "ホームノードを確認しています。",
        ),
        (
            Phase::Failed,
            "The home node could not be checked.",
            "ホームノードを確認できませんでした。",
        ),
        (
            Phase::Compatible,
            "The app and home node use compatible versions.",
            "アプリとホームノードのバージョンに互換性があります。",
        ),
        (
            Phase::Unreported,
            "This home node does not report app compatibility.",
            "このホームノードは、アプリとの互換性を知らせません。",
        ),
        (
            Phase::UpdateApp,
            "This app is too old to use the home node. Update the app.",
            "アプリが古いため、ホームノードと通信できません。アプリを更新してください。",
        ),
        (
            Phase::UpdateNode,
            "The home node is too old for this app. Ask the node's owner to update it.",
            "ホームノードが古いため、このアプリは通信できません。ノードの管理者に伝えてください。",
        ),
    ] {
        assert_eq!(phase.message(Words::English), english);
        assert_eq!(phase.message(Words::Japanese), japanese);
    }
}
