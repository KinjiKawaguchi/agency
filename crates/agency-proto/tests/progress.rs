//! The shared sample of `OrgProgress` (docs/protocol.md, "Progress") reads as the type and says what it read.
use agency_proto::progress::OrgProgress;
use serde_json::Value;

const SAMPLE: &str = include_str!("../../../testdata/progress.sample.json");

#[test]
fn the_sample_reads_and_is_written_back_as_it_is() {
    let progress: OrgProgress = serde_json::from_str(SAMPLE).unwrap();
    assert_eq!(progress.org.as_str(), "acme");
    assert_eq!(progress.merged.total(), 6);
    let written = serde_json::to_value(&progress).unwrap();
    let kept: Value = serde_json::from_str(SAMPLE).unwrap();
    assert_eq!(written, kept, "a field left out stays left out, never null");
}

#[test]
fn a_ratio_left_out_reads_as_none() {
    let mut kept: Value = serde_json::from_str(SAMPLE).unwrap();
    kept["ratios"] = serde_json::json!({});
    let progress: OrgProgress = serde_json::from_value(kept).unwrap();
    assert_eq!(progress.ratios.utilization, None);
    assert_eq!(progress.ratios.cost_per_merged_feat_usd, None);
}
