//! `POST /api/diagnostics`: the crashes and hangs an app reports to its owner's own node. The owner writes it, a guest
//! or a stranger writes nothing, a body over the limit is refused unread, and no body of any shape makes the node keep
//! more than the caps allow or anything the type does not name.
mod common;

use agency_adapters::client_api::reportable_routes;
use agency_adapters::diagnostics::FileDiagnostics;
use agency_core::ports::DiagnosticStore;
use agency_proto::clock::{self, OffsetDateTime};
use agency_proto::diagnostics::{
    DiagnosticReport, StoredDiagnostic, MOST_BODY_BYTES, MOST_PAYLOADS_A_DAY,
};
use common::access::PUBLIC_HOST;
use common::guests::{call, with_guest, CAROL};
use common::{agency_in, alice, Running, TOKEN};
use reqwest::{Client, Method, StatusCode};
use serde_json::{json, Value};
use std::os::unix::fs::PermissionsExt;

const SAMPLE: &str = include_str!("../../../testdata/diagnostics.sample.json");

/// The sample, its spans moved to the node's clock in these tests (`common::T0`).
fn report() -> Value {
    let mut report: Value = serde_json::from_str(SAMPLE).unwrap();
    for payload in report["payloads"].as_array_mut().unwrap() {
        payload["from"] = json!("2026-11-24T11:00:00Z");
        payload["to"] = json!("2026-11-24T11:30:00Z");
    }
    report
}

/// A report of `count` payloads, each its own (a different hang).
fn distinct(first: u64, count: u64) -> Value {
    let mut report = report();
    let one = report["payloads"][1].clone();
    report["payloads"] = Value::Array(
        (first..first + count)
            .map(|n| {
                let mut payload = one.clone();
                payload["hangMs"] = json!(n);
                payload
            })
            .collect(),
    );
    report
}

async fn send(running: &Running, body: Vec<u8>) -> reqwest::Response {
    Client::new()
        .post(format!("{}/api/diagnostics", running.url()))
        .header("x-agency-token", TOKEN)
        .header("content-type", "application/json")
        .body(body)
        .send()
        .await
        .unwrap()
}

async fn send_json(running: &Running, body: &Value) -> (StatusCode, Value) {
    let response = send(running, serde_json::to_vec(body).unwrap()).await;
    (
        response.status(),
        response.json().await.unwrap_or(Value::Null),
    )
}

/// Every line the node kept, as the typed value.
fn kept(running: &Running) -> Vec<StoredDiagnostic> {
    let dir = running.data_dir().join("diagnostics");
    let mut files: Vec<_> = std::fs::read_dir(&dir)
        .map(|entries| entries.flatten().map(|entry| entry.path()).collect())
        .unwrap_or_default();
    files.sort();
    files
        .iter()
        .flat_map(|path| {
            std::fs::read_to_string(path)
                .unwrap()
                .lines()
                .map(str::to_owned)
                .collect::<Vec<_>>()
        })
        .map(|line| serde_json::from_str(&line).unwrap_or_else(|error| panic!("{error}: {line}")))
        .collect()
}

#[test]
fn it_is_no_route_a_client_may_time() {
    assert!(!reportable_routes()
        .iter()
        .any(|route| route.contains("/api/diagnostics")));
}

#[tokio::test]
async fn the_owner_sends_a_report_and_the_node_keeps_each_payload_once_in_a_file_only_it_can_read()
{
    let (alice, _) = alice().await;
    let (status, answer) = send_json(&alice, &report()).await;
    assert_eq!(
        (status, &answer),
        (
            StatusCode::OK,
            &json!({ "accepted": 4, "duplicates": 0, "dropped": 0 })
        )
    );
    assert_eq!(kept(&alice).len(), 4);
    let file = alice.data_dir().join("diagnostics/2026-11.jsonl");
    assert_eq!(
        std::fs::metadata(&file).unwrap().permissions().mode() & 0o777,
        0o600
    );

    let (status, again) = send_json(&alice, &report()).await;
    assert_eq!(
        (status, &again),
        (
            StatusCode::OK,
            &json!({ "accepted": 0, "duplicates": 4, "dropped": 0 })
        )
    );
    assert_eq!(
        kept(&alice).len(),
        4,
        "a retry after a lost answer changes nothing"
    );
}

#[tokio::test]
async fn a_request_without_the_write_token_stores_nothing() {
    let (alice, _) = alice().await;
    let response = Client::new()
        .post(format!("{}/api/diagnostics", alice.url()))
        .json(&report())
        .send()
        .await
        .unwrap();
    assert!(response.status().is_client_error(), "{}", response.status());
    assert!(kept(&alice).is_empty());
}

#[tokio::test]
async fn a_guest_and_a_stranger_write_nothing_and_the_owner_writes() {
    let (alice, _) = with_guest().await;
    for (who, email) in [("a guest", CAROL), ("a stranger", "mallory@example.com")] {
        let (status, _) = call(
            &alice,
            Method::POST,
            "/api/diagnostics",
            email,
            Some(report()),
        )
        .await;
        assert_eq!(status, 403, "{who}");
        assert!(kept(&alice).is_empty(), "{who} wrote");
    }
    let response = Client::new()
        .post(format!("{}/api/diagnostics", alice.url()))
        .header("host", PUBLIC_HOST)
        .header("cf-ray", "1")
        .header("x-agency-token", TOKEN)
        .json(&report())
        .send()
        .await
        .unwrap();
    assert_ne!(response.status(), 200, "no sign-in at all");
    assert!(kept(&alice).is_empty());
    let (status, answer) = call(
        &alice,
        Method::POST,
        "/api/diagnostics",
        "alice@example.com",
        Some(report()),
    )
    .await;
    assert_eq!((status, answer["accepted"].as_u64()), (200, Some(4)));
}

#[tokio::test]
async fn a_body_over_sixty_four_kibibytes_is_refused_unread_and_exactly_that_is_not() {
    let (alice, _) = alice().await;
    let mut body = serde_json::to_vec(&report()).unwrap();
    let padding = MOST_BODY_BYTES - body.len();
    body.extend(std::iter::repeat_n(b' ', padding));
    assert_eq!(body.len(), MOST_BODY_BYTES);
    assert_eq!(
        send(&alice, body.clone()).await.status(),
        200,
        "exactly the limit"
    );
    body.push(b' ');
    assert_eq!(send(&alice, body).await.status(), 413);
    let mut huge = serde_json::to_vec(&distinct(1000, 3)).unwrap();
    huge.extend(vec![b'x'; 1 << 20]);
    assert_eq!(send(&alice, huge).await.status(), 413, "whatever it holds");
    assert_eq!(kept(&alice).len(), 4, "only the first, exact one was kept");
}

#[tokio::test]
async fn a_report_that_is_not_the_shape_is_refused_whole_and_stores_nothing() {
    let (alice, _) = alice().await;
    let mut bad = vec![];
    bad.push(b"not json".to_vec());
    bad.push(b"[]".to_vec());
    bad.push(Vec::new());
    for edit in [
        |r: &mut Value| r["client"] = json!("android"),
        |r: &mut Value| r["payloads"] = json!([]),
        |r: &mut Value| r["payloads"] = json!("none"),
        |r: &mut Value| r["deviceClass"] = json!("iPhone15,2"),
        |r: &mut Value| r["os"] = json!(""),
        |r: &mut Value| r["os"] = json!("a".repeat(65)),
        |r: &mut Value| r["app"]["version"] = json!("1.0\u{0}"),
        |r: &mut Value| r["app"]["build"] = json!("\u{202e}412"),
        |r: &mut Value| drop(r.as_object_mut().unwrap().remove("app")),
        |r: &mut Value| {
            r["payloads"] = json!(vec![
                json!({"kind": "crash", "from": "x", "to": "y", "frames": []});
                21
            ])
        },
    ] {
        let mut one = report();
        edit(&mut one);
        bad.push(serde_json::to_vec(&one).unwrap());
    }
    for body in bad {
        let response = send(&alice, body.clone()).await;
        assert_eq!(response.status(), 400, "{}", String::from_utf8_lossy(&body));
    }
    assert!(kept(&alice).is_empty());
}

/// The command drops what is past its retention by the machine's clock, so the payload kept here is of now.
#[test]
fn agency_diagnostics_prints_what_the_data_directory_keeps() {
    let root = tempfile::tempdir().unwrap();
    let data = root.path().join("node");
    let now = OffsetDateTime::now_utc();
    let mut sent = report();
    sent["payloads"][1]["from"] = json!(clock::format(now));
    sent["payloads"][1]["to"] = json!(clock::format(now));
    let sent: DiagnosticReport = serde_json::from_value(sent).unwrap();
    let stored = StoredDiagnostic {
        received_at: clock::format(now),
        client: sent.client,
        app: sent.app,
        os: sent.os,
        device_class: sent.device_class,
        payload: sent.payloads[1].clone(),
    };
    FileDiagnostics::new(&data)
        .append(now, vec![stored.clone()])
        .unwrap();

    let output = agency_in(&data)
        .args(["diagnostics", "--json"])
        .output()
        .unwrap();

    assert!(output.status.success(), "{output:?}");
    let printed: StoredDiagnostic = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(printed, stored);
}

#[tokio::test]
async fn payloads_that_pass_a_limit_are_dropped_alone_and_counted() {
    let (alice, _) = alice().await;
    let mut mixed = report();
    mixed["payloads"][0]["frames"] = json!(vec![mixed["payloads"][0]["frames"][0].clone(); 129]);
    mixed["payloads"][1]["kind"] = json!("explosion");
    let (status, answer) = send_json(&alice, &mixed).await;
    assert_eq!(
        (status, &answer),
        (
            StatusCode::OK,
            &json!({ "accepted": 2, "duplicates": 0, "dropped": 2 })
        )
    );
    assert_eq!(kept(&alice).len(), 2);
}

#[tokio::test]
async fn beyond_two_hundred_payloads_in_a_day_the_node_waits_and_stores_nothing_more() {
    let (alice, _) = alice().await;
    for batch in 0..(MOST_PAYLOADS_A_DAY as u64 / 20) {
        let (status, answer) = send_json(&alice, &distinct(batch * 20, 20)).await;
        assert_eq!(
            (status, answer["accepted"].as_u64()),
            (StatusCode::OK, Some(20)),
            "{batch}"
        );
    }
    let response = send(&alice, serde_json::to_vec(&distinct(5_000, 1)).unwrap()).await;
    assert_eq!(response.status(), 429);
    let retry: u64 = response.headers()["retry-after"]
        .to_str()
        .unwrap()
        .parse()
        .unwrap();
    assert_eq!(retry, 12 * 3600, "until the next UTC midnight, from noon");
    assert_eq!(kept(&alice).len(), MOST_PAYLOADS_A_DAY);
}

/// A generator that needs nothing but a seed: the same bodies on every run.
struct Seed(u64);

impl Seed {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    fn below(&mut self, n: usize) -> usize {
        (self.next() % n.max(1) as u64) as usize
    }
}

/// The reports a client could send at the edges of each field: empty, at the cap, one over, with a control character,
/// a number out of range, the wrong type, and each field left out.
fn edges() -> Vec<Value> {
    let long = |n: usize| json!("a".repeat(n));
    let field_values = [
        json!(null),
        json!(""),
        json!(0),
        json!(-1),
        json!(u64::MAX),
        json!(1.5),
        json!([]),
        json!({}),
        json!("\u{0}"),
        json!("a\nb"),
        long(64),
        long(65),
        long(128),
        long(129),
        long(200),
        long(201),
        long(70_000),
    ];
    let paths: [&[&str]; 14] = [
        &["client"],
        &["app"],
        &["app", "version"],
        &["app", "build"],
        &["os"],
        &["deviceClass"],
        &["payloads"],
        &["payloads", "0", "kind"],
        &["payloads", "0", "from"],
        &["payloads", "0", "to"],
        &["payloads", "0", "hangMs"],
        &["payloads", "0", "terminationReason"],
        &["payloads", "0", "frames"],
        &["payloads", "0", "frames", "0", "uuid"],
    ];
    let mut reports = vec![];
    for path in paths {
        for value in &field_values {
            let mut one = report();
            let mut at = &mut one;
            for step in &path[..path.len() - 1] {
                at = match step.parse::<usize>() {
                    Ok(index) => &mut at[index],
                    Err(_) => &mut at[*step],
                };
            }
            match path[path.len() - 1].parse::<usize>() {
                Ok(index) => at[index] = value.clone(),
                Err(_) => at[path[path.len() - 1]] = value.clone(),
            }
            reports.push(one);
        }
        let mut left_out = report();
        let mut at = &mut left_out;
        for step in &path[..path.len() - 1] {
            at = match step.parse::<usize>() {
                Ok(index) => &mut at[index],
                Err(_) => &mut at[*step],
            };
        }
        if let Some(object) = at.as_object_mut() {
            object.remove(path[path.len() - 1]);
        }
        reports.push(left_out);
    }
    reports
}

#[tokio::test]
async fn no_body_makes_the_node_fail_keep_more_than_the_caps_allow_or_keep_what_the_type_does_not_name(
) {
    let (alice, _) = alice().await;
    let mut seed = Seed(0x9E37_79B9_7F4A_7C15);
    let mut bodies: Vec<Vec<u8>> = vec![];
    // Arbitrary bytes, and arbitrary text that begins like JSON.
    for _ in 0..150 {
        let length = seed.below(3000);
        bodies.push((0..length).map(|_| seed.next() as u8).collect());
        let text: Vec<u8> = (0..seed.below(800))
            .map(|_| b"{}[]\":,0123456789abcdefnult \\\n"[seed.below(30)])
            .collect();
        bodies.push(text);
    }
    // Nesting far past what a parser may follow.
    bodies.push(vec![b'['; 60_000]);
    bodies.push([vec![b'{'; 30_000], vec![b'}'; 30_000]].concat());
    // The edges of every field, and a valid report with bytes changed, cut, or doubled.
    for one in edges() {
        let mut planted = one.clone();
        planted["unknownField"] = json!("SECRET_MARKER");
        bodies.push(serde_json::to_vec(&planted).unwrap());
    }
    for _ in 0..150 {
        let mut valid = serde_json::to_vec(&report()).unwrap();
        match seed.below(3) {
            0 => {
                for _ in 0..1 + seed.below(5) {
                    let at = seed.below(valid.len());
                    valid[at] = seed.next() as u8;
                }
            }
            1 => valid.truncate(seed.below(valid.len())),
            _ => valid.extend_from_slice(&valid.clone()),
        }
        bodies.push(valid);
    }
    for body in bodies {
        let response = send(&alice, body.clone()).await;
        let status = response.status().as_u16();
        assert!(
            matches!(status, 200 | 400 | 413 | 429),
            "{status} for {:?}",
            String::from_utf8_lossy(&body[..body.len().min(200)])
        );
    }
    let stored = kept(&alice);
    assert!(stored.len() <= MOST_PAYLOADS_A_DAY, "{}", stored.len());
    let text = serde_json::to_string(&stored).unwrap();
    assert!(
        !text.contains("SECRET_MARKER"),
        "a field the type does not name was kept"
    );
    let on_disk: u64 = std::fs::read_dir(alice.data_dir().join("diagnostics"))
        .map(|entries| {
            entries
                .flatten()
                .map(|entry| entry.metadata().unwrap().len())
                .sum()
        })
        .unwrap_or(0);
    assert!(on_disk <= agency_proto::diagnostics::MOST_STORE_BYTES);
    let ids: std::collections::HashSet<String> = stored
        .iter()
        .map(|one| agency_proto::diagnostics::payload_id(&one.payload))
        .collect();
    assert_eq!(ids.len(), stored.len(), "no payload twice");
}
