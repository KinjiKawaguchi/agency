//! What a node does with a report of diagnostics (docs/protocol.md, "Diagnostics"): it keeps the typed value of each
//! payload that is well formed and within the limits, and says how many it kept, had already, and dropped. Nothing but
//! the typed value is kept, so nothing the type does not name reaches the store.
use crate::error::Error;
use crate::ports::{DiagnosticStore, NotAppended};
use agency_proto::clock::{self, Duration, OffsetDateTime};
use agency_proto::diagnostics::{
    DiagnosticAnswer, DiagnosticIntake, DiagnosticPayload, StoredDiagnostic, MOST_BINARY_CHARS,
    MOST_FRAMES, MOST_FUTURE_DAYS, MOST_LABEL_CHARS, MOST_PAYLOADS, MOST_REASON_CHARS,
    RETENTION_DAYS,
};
use agency_proto::org::has_hidden;

/// Why a report was not taken.
#[derive(Debug)]
pub enum Refused {
    /// The report is not the shape, or holds no payload or too many: nothing was stored.
    Malformed(String),
    /// A cap of the store is reached: nothing was stored, and the app may send it again after this many seconds.
    Full { retry_after_seconds: u64 },
    /// The store could not be written.
    Failed(Error),
}

/// Judges each payload of `intake` and stores the ones that pass. A payload that is not the shape (an unknown kind,
/// a wrong type), has a text over its cap or with a hidden character, a frame count over the limit, a UUID that is not
/// one, a binary that is not a file name, a span that is backwards, older than the retention or later than `now` by
/// more than a day, is dropped alone. A report whose `os`, `app.version` or `app.build` is not a label is refused whole.
pub fn receive(
    store: &dyn DiagnosticStore,
    now: OffsetDateTime,
    intake: DiagnosticIntake,
) -> Result<DiagnosticAnswer, Refused> {
    if intake.payloads.is_empty() {
        return Err(Refused::Malformed(
            "a report holds at least one payload".into(),
        ));
    }
    if intake.payloads.len() > MOST_PAYLOADS {
        return Err(Refused::Malformed(format!(
            "a report holds at most {MOST_PAYLOADS} payloads"
        )));
    }
    let labels_fit = [&intake.os, &intake.app.version, &intake.app.build]
        .into_iter()
        .all(|text| is_label(text, MOST_LABEL_CHARS));
    if !labels_fit {
        return Err(Refused::Malformed(format!(
            "os, app.version and app.build are each 1 to {MOST_LABEL_CHARS} characters with no control character"
        )));
    }
    let received_at = clock::format(now);
    let kept: Vec<StoredDiagnostic> = intake
        .payloads_typed()
        .into_iter()
        .flatten()
        .filter(|payload| is_acceptable(payload, now))
        .map(|payload| StoredDiagnostic {
            received_at: received_at.clone(),
            client: intake.client,
            app: intake.app.clone(),
            os: intake.os.clone(),
            device_class: intake.device_class,
            payload,
        })
        .collect();
    let dropped = (intake.payloads.len() - kept.len()) as u64;
    match store.append(now, kept) {
        Ok(appended) => Ok(DiagnosticAnswer {
            accepted: appended.accepted,
            duplicates: appended.duplicates,
            dropped,
        }),
        Err(NotAppended::Full {
            retry_after_seconds,
        }) => Err(Refused::Full {
            retry_after_seconds,
        }),
        Err(NotAppended::Failed(error)) => Err(Refused::Failed(error)),
    }
}

/// A text of 1 to `most` characters with no control or hidden character.
fn is_label(text: &str, most: usize) -> bool {
    !text.is_empty() && text.chars().count() <= most && !has_hidden(text)
}

/// A file name of 1 to `MOST_BINARY_CHARS` characters: no `/` or `\`, and not `.` or `..`.
fn is_binary_name(text: &str) -> bool {
    is_label(text, MOST_BINARY_CHARS) && !text.contains(['/', '\\']) && text != "." && text != ".."
}

/// A text of at most `most` characters with no control or hidden character; empty is allowed.
fn is_text(text: &str, most: usize) -> bool {
    text.chars().count() <= most && !has_hidden(text)
}

/// `8-4-4-4-12` hexadecimal digits.
fn is_uuid(text: &str) -> bool {
    text.len() == 36
        && text.bytes().enumerate().all(|(at, byte)| match at {
            8 | 13 | 18 | 23 => byte == b'-',
            _ => byte.is_ascii_hexdigit(),
        })
}

fn is_acceptable(payload: &DiagnosticPayload, now: OffsetDateTime) -> bool {
    if payload.frames.len() > MOST_FRAMES {
        return false;
    }
    let frames_fit = payload
        .frames
        .iter()
        .all(|frame| is_binary_name(&frame.binary) && is_uuid(&frame.uuid));
    let reason_fits = payload
        .termination_reason
        .as_deref()
        .is_none_or(|reason| is_text(reason, MOST_REASON_CHARS));
    frames_fit && reason_fits && is_span_in_window(payload, now)
}

/// The span runs forward, ended within the retention, and not more than a day after `now`.
fn is_span_in_window(payload: &DiagnosticPayload, now: OffsetDateTime) -> bool {
    let (Some(from), Some(to)) = (clock::parse(&payload.from), clock::parse(&payload.to)) else {
        return false;
    };
    from <= to
        && to >= now - Duration::days(RETENTION_DAYS)
        && to <= now + Duration::days(MOST_FUTURE_DAYS)
}
