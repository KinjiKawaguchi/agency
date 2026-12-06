//! What the apps report of their own crashes and hangs to their home node (`POST /api/diagnostics`, docs/protocol.md,
//! "Diagnostics"): the report MetricKit gives, cut down to the kind, the span, the numbers that name the failure and the
//! call stack as build layout (binary, UUID, offset, address). It holds no path, no account, no node address, no free
//! text and nothing the owner wrote. The node stores the typed value written out again, so nothing outside the type
//! reaches the disk.
use crate::canonical::canonical_of;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use ts_rs::TS;

/// The most bytes a request may be; a larger one is refused (413) before it is read as JSON.
pub const MOST_BODY_BYTES: usize = 64 * 1024;
/// The most payloads a report may hold; more is refused whole (400).
pub const MOST_PAYLOADS: usize = 20;
/// The most frames a payload may hold; one with more is dropped.
pub const MOST_FRAMES: usize = 128;
/// The most characters of a frame's `binary`.
pub const MOST_BINARY_CHARS: usize = 128;
/// The most characters of `terminationReason`.
pub const MOST_REASON_CHARS: usize = 200;
/// The most characters of `os`, `app.version` and `app.build`.
pub const MOST_LABEL_CHARS: usize = 64;
/// How long the node keeps a diagnostic, in days; a payload whose span ended before that is dropped.
pub const RETENTION_DAYS: i64 = 90;
/// How far after the node's clock a span may end, in days.
pub const MOST_FUTURE_DAYS: i64 = 1;
/// The most payloads the node stores in one UTC day; beyond it a report waits (429).
pub const MOST_PAYLOADS_A_DAY: usize = 200;
/// The most bytes the stored files may hold in all; beyond it a report waits (429).
pub const MOST_STORE_BYTES: u64 = 8 * 1024 * 1024;

/// Who sent the report.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
#[ts(export)]
pub enum DiagnosticClient {
    Ios,
    Mac,
}

/// The coarse kind of device: never a model identifier.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub enum DeviceClass {
    #[serde(rename = "iPhone")]
    IPhone,
    #[serde(rename = "iPad")]
    IPad,
    #[serde(rename = "Mac")]
    Mac,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum DiagnosticKind {
    Crash,
    Hang,
    CpuException,
    DiskWrite,
}

/// The app's own version and build.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct AppBuild {
    pub version: String,
    pub build: String,
}

/// One entry of a call stack, innermost first, as the OS gives it: build layout, nothing of the owner's.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct DiagnosticFrame {
    pub binary: String,
    pub uuid: String,
    #[ts(type = "number")]
    pub offset: u64,
    #[ts(type = "number")]
    pub address: u64,
}

/// One crash, hang, CPU exception or disk-write exception. `from` and `to` are the RFC 3339 times of the span MetricKit
/// reports.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, optional_fields)]
pub struct DiagnosticPayload {
    pub kind: DiagnosticKind,
    pub from: String,
    pub to: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(type = "number")]
    pub signal: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(type = "number")]
    pub exception_type: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(type = "number")]
    pub exception_code: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub termination_reason: Option<String>,
    /// How long the app did not answer, in milliseconds (a hang).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(type = "number")]
    pub hang_ms: Option<u64>,
    pub frames: Vec<DiagnosticFrame>,
}

/// What an app sends: its own identity and a batch of payloads.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct DiagnosticReport {
    pub client: DiagnosticClient,
    pub app: AppBuild,
    /// Like `iOS 26.1`.
    pub os: String,
    pub device_class: DeviceClass,
    pub payloads: Vec<DiagnosticPayload>,
}

/// What a node reads of a request before it judges each payload: the report's own part typed and the payloads as
/// they came, so that one payload that is not the shape (an unknown kind, a wrong type) is dropped alone and the
/// others are kept. Fields the type does not name are ignored.
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DiagnosticIntake {
    pub client: DiagnosticClient,
    pub app: AppBuild,
    pub os: String,
    pub device_class: DeviceClass,
    pub payloads: Vec<serde_json::Value>,
}

impl DiagnosticIntake {
    /// Each payload as the type, or none for one that is not the shape (an unknown kind, a wrong type, a missing
    /// field). Fields the type does not name are left out.
    pub fn payloads_typed(&self) -> Vec<Option<DiagnosticPayload>> {
        self.payloads
            .iter()
            .map(|value| serde_json::from_value(value.clone()).ok())
            .collect()
    }
}

/// What the node did with a report: the payloads it kept, the ones it had already, and the ones it dropped.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct DiagnosticAnswer {
    #[ts(type = "number")]
    pub accepted: u64,
    #[ts(type = "number")]
    pub duplicates: u64,
    #[ts(type = "number")]
    pub dropped: u64,
}

/// A payload as the node keeps it: its own typed value beside the report's identity and the node's time.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StoredDiagnostic {
    pub received_at: String,
    pub client: DiagnosticClient,
    pub app: AppBuild,
    pub os: String,
    pub device_class: DeviceClass,
    pub payload: DiagnosticPayload,
}

/// The id of a payload: the SHA-256 of its canonical JSON, in lowercase hex, so that the same payload sent twice is one.
pub fn payload_id(payload: &DiagnosticPayload) -> String {
    let canonical = canonical_of(payload).expect("a payload is plain data");
    Sha256::digest(canonical.as_bytes())
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}
