//! The host the maintenance plugin reads from: the one origin of its token. It is a setting of the plugin's entry in
//! `config.json`, never of a request, so that nothing a request holds can steer where the token goes; without it the
//! host is GitHub's.
use crate::built_in_http::Origin;
use agency_proto::plugin::SettingValue;
use agency_proto::public_address::names_a_local_place;
use std::collections::BTreeMap;

/// The setting that names the origin of the API: `https://<host>`, with a port when it has one and nothing else.
pub const API_ORIGIN: &str = "api-origin";

/// The origin the settings name, `None` when they name none, or why it cannot be used (the words continue `settings`:
/// `.api-origin is not an https origin`). The words never hold the value.
pub fn named_origin(settings: &BTreeMap<String, SettingValue>) -> Result<Option<Origin>, String> {
    let text = match settings.get(API_ORIGIN) {
        None => return Ok(None),
        Some(SettingValue::Text(text)) => text,
        Some(_) => return Err(format!(".{API_ORIGIN} is not text")),
    };
    let origin = Origin::parse_https(text).ok_or_else(|| {
        format!(".{API_ORIGIN} is not an https origin (https://host, with no user, path or query)")
    })?;
    if names_a_local_place(text) {
        return Err(format!(
            ".{API_ORIGIN} names an address that is not on the public internet"
        ));
    }
    Ok(Some(origin))
}
