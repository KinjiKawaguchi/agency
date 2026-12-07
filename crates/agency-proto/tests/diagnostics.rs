//! The wire type of the diagnostics the apps report (docs/protocol.md, "Diagnostics").
use agency_proto::diagnostics::{
    payload_id, DiagnosticIntake, DiagnosticKind, DiagnosticPayload, DiagnosticReport,
};
use serde_json::{json, Value};

const SAMPLE: &str = include_str!("../../../testdata/diagnostics.sample.json");

fn sample() -> Value {
    serde_json::from_str(SAMPLE).unwrap()
}

#[test]
fn the_shared_sample_decodes_with_each_of_the_four_kinds_and_writes_out_as_it_is() {
    let report: DiagnosticReport = serde_json::from_str(SAMPLE).unwrap();
    let kinds: Vec<DiagnosticKind> = report.payloads.iter().map(|one| one.kind).collect();
    assert_eq!(
        kinds,
        [
            DiagnosticKind::Crash,
            DiagnosticKind::Hang,
            DiagnosticKind::CpuException,
            DiagnosticKind::DiskWrite
        ]
    );
    assert_eq!(serde_json::to_value(&report).unwrap(), sample());
}

#[test]
fn a_payload_the_node_reads_holds_only_what_the_type_names() {
    let mut value = sample()["payloads"][0].clone();
    value["homeDirectory"] = json!("/Users/someone");
    value["frames"][0]["symbol"] = json!("secretFunction");
    let payload: DiagnosticPayload = serde_json::from_value(value).unwrap();
    let written = serde_json::to_string(&payload).unwrap();
    assert!(!written.contains("someone") && !written.contains("secretFunction"));
}

#[test]
fn the_id_of_a_payload_is_the_same_for_the_same_payload_however_it_was_written() {
    let plain: DiagnosticPayload = serde_json::from_value(sample()["payloads"][1].clone()).unwrap();
    let mut shuffled = sample()["payloads"][1].clone();
    shuffled["extra"] = json!("ignored");
    let reordered: DiagnosticPayload = serde_json::from_value(shuffled).unwrap();
    assert_eq!(payload_id(&plain), payload_id(&reordered));
    assert_eq!(payload_id(&plain).len(), 64);
    let other: DiagnosticPayload = serde_json::from_value(sample()["payloads"][2].clone()).unwrap();
    assert_ne!(payload_id(&plain), payload_id(&other));
    let mut later = plain.clone();
    later.hang_ms = Some(3201);
    assert_ne!(
        payload_id(&plain),
        payload_id(&later),
        "one number is another payload"
    );
}

#[test]
fn a_report_reads_the_payloads_one_by_one_so_that_one_that_is_not_the_shape_costs_only_itself() {
    let mut report = sample();
    report["payloads"][1]["kind"] = json!("explosion");
    report["payloads"][2]["frames"] = json!("none");
    let intake: DiagnosticIntake = serde_json::from_value(report).unwrap();
    let typed = intake.payloads_typed();
    assert_eq!(typed.len(), 4);
    assert!(typed[0].is_some() && typed[1].is_none() && typed[2].is_none() && typed[3].is_some());
}

#[test]
fn the_report_itself_must_be_the_shape() {
    for edit in [
        |r: &mut Value| r["client"] = json!("android"),
        |r: &mut Value| r["deviceClass"] = json!("iPhone15,2"),
        |r: &mut Value| drop(r.as_object_mut().unwrap().remove("app")),
        |r: &mut Value| r["payloads"] = json!("none"),
    ] {
        let mut report = sample();
        edit(&mut report);
        assert!(serde_json::from_value::<DiagnosticIntake>(report).is_err());
    }
}

#[test]
fn the_store_holds_at_most_the_8_mib_the_protocol_states() {
    // Written out, so that a change of the arithmetic that makes the constant is a change of this number.
    assert_eq!(agency_proto::diagnostics::MOST_STORE_BYTES, 8_388_608);
}
