//! Which version of the Client API an app speaks (docs/compatibility.md, "Node and apps"; agency#1092). An app that
//! speaks a newer version than the oldest one the node serves says so in `x-agency-client-api`; the guard reads it
//! into `AskedApi`, and a route whose answer changed with a version answers in `served`. A route that never changed
//! reads nothing of it. The node release that raises `clientApi` to N keeps every route of N-1 as it was for an app
//! that says nothing, so an app is never broken by updating the node.
use agency_proto::client_version::API_HEADER;
use axum::http::HeaderMap;

/// What the app said it speaks: `None` when it sent no `x-agency-client-api`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AskedApi(pub Option<u32>);

/// The most digits of the header's number.
const MAX_DIGITS: usize = 6;

/// The header of a request, or why it is refused: a value that is no number of 1 to 6 digits.
pub fn asked(headers: &HeaderMap) -> Result<AskedApi, &'static str> {
    let Some(value) = headers.get(API_HEADER) else {
        return Ok(AskedApi(None));
    };
    let text = value.to_str().unwrap_or_default();
    let is_number =
        (1..=MAX_DIGITS).contains(&text.len()) && text.bytes().all(|b| b.is_ascii_digit());
    match text.parse::<u32>() {
        Ok(version) if is_number => Ok(AskedApi(Some(version))),
        _ => Err("x-agency-client-api must be the number of a Client API version, such as 1"),
    }
}

/// The version a route that serves `oldest` to `current` answers in: the one the app asked for; the oldest when it
/// asked for none, as an app that predates the header is; the current when it asked for a newer one. An app that
/// asks for a version older than `oldest` is refused, with what to do, since no answer would read right to it.
pub fn served(asked: AskedApi, oldest: u32, current: u32) -> Result<u32, String> {
    match asked.0 {
        None => Ok(oldest),
        Some(version) if version < oldest => Err(format!(
            "this app speaks Client API {version}, which this node no longer serves (it serves {oldest} to {current}): update the app"
        )),
        Some(version) => Ok(version.min(current)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::http::HeaderValue;

    fn headers(value: Option<&str>) -> HeaderMap {
        let mut headers = HeaderMap::new();
        if let Some(value) = value {
            headers.insert(API_HEADER, HeaderValue::from_str(value).unwrap());
        }
        headers
    }

    #[test]
    fn the_header_is_a_number_or_the_request_is_refused() {
        assert_eq!(asked(&headers(None)), Ok(AskedApi(None)));
        assert_eq!(asked(&headers(Some("2"))), Ok(AskedApi(Some(2))));
        assert_eq!(
            asked(&headers(Some("999999"))),
            Ok(AskedApi(Some(999_999))),
            "six digits are the most, and they are read"
        );
        for bad in ["", "two", "-1", "1.0", " 1", "1234567", "+1"] {
            assert!(asked(&headers(Some(bad))).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn an_app_that_says_nothing_gets_the_oldest_and_one_ahead_gets_the_current() {
        assert_eq!(served(AskedApi(None), 1, 2), Ok(1));
        assert_eq!(served(AskedApi(Some(1)), 1, 2), Ok(1));
        assert_eq!(served(AskedApi(Some(2)), 1, 2), Ok(2));
        assert_eq!(served(AskedApi(Some(3)), 1, 2), Ok(2));
        let refused = served(AskedApi(Some(1)), 2, 3).unwrap_err();
        assert!(refused.contains("update the app"), "{refused}");
    }
}
