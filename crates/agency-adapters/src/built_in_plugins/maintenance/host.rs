//! The host the maintenance plugin reads from: the one origin of its token, and the base path on it that its calls go
//! under. It is a setting of the plugin's entry in `config.json`, never of a request, so that nothing a request holds
//! can steer where the token goes; without it the host is GitHub's.
use crate::built_in_http::Origin;
use agency_proto::plugin::SettingValue;
use agency_proto::public_address::names_a_local_place;
use std::collections::BTreeMap;

/// The setting that names the origin of the API: `https://<host>`, with a port when it has one, and with the base path
/// of a GitHub Enterprise Server's API (`/api/v3`) when it has one, and nothing else.
pub const API_ORIGIN: &str = "api-origin";

/// The one base path the setting may carry: where a GitHub Enterprise Server serves its REST API.
const API_PATH: [&str; 2] = ["api", "v3"];
/// `API_PATH` as the setting writes it, closing the text: no final `/` after it.
const API_PATH_TEXT: &str = "/api/v3";

/// The origin the settings name, `None` when they name none, or why it cannot be used (the words continue `settings`:
/// `.api-origin is not an https origin`). The words never hold the value.
pub fn named_origin(settings: &BTreeMap<String, SettingValue>) -> Result<Option<Origin>, String> {
    let text = match settings.get(API_ORIGIN) {
        None => return Ok(None),
        Some(SettingValue::Text(text)) => text,
        Some(_) => return Err(format!(".{API_ORIGIN} is not text")),
    };
    let origin = parse(text).ok_or_else(|| {
        format!(
            ".{API_ORIGIN} is not an https origin \
             (https://host or https://host{API_PATH_TEXT}, with no user, other path or query)"
        )
    })?;
    if names_a_local_place(text) {
        return Err(format!(
            ".{API_ORIGIN} names an address that is not on the public internet"
        ));
    }
    Ok(Some(origin))
}

/// The origin of a text, read as it is given and not as a parser would make it: `https://<host>[:port]` with or without
/// a final `/`, or the same with no final `/` and then `/api/v3`, byte for byte. The text before `/api/v3` must not end
/// in a `/` of its own, so that `https://<host>//api/v3` is no origin.
fn parse(text: &str) -> Option<Origin> {
    match text.strip_suffix(API_PATH_TEXT) {
        Some(origin) if !origin.ends_with('/') => {
            Origin::parse_https(origin).map(|origin| origin.under(&API_PATH))
        }
        Some(_) => None,
        None => Origin::parse_https(text),
    }
}
