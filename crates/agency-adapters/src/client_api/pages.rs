//! The web client's own files and its page, which carries the write token.
use super::{refuse, ClientApi, Shared};
use axum::body::Body;
use axum::extract::State;
use axum::http::{header, HeaderMap, HeaderValue, StatusCode, Uri};
use axum::response::{IntoResponse, Response};

/// The attribute of `<meta name="agency-token">` that the web client's build leaves for the node to fill in.
const TOKEN_PLACEHOLDER: &str = "content=\"__AGENCY_TOKEN__\"";
const PAGE_POLICY: &str = "default-src 'self'; script-src 'self'; style-src 'self'; img-src 'self' data:; connect-src 'self'; frame-ancestors 'none'; base-uri 'none'; form-action 'none'";
/// The page may use the microphone (voice input for a message) and no page embedded in it may.
const PERMISSIONS_POLICY: &str = "microphone=(self)";
/// The page that draws an author's mock (`web/public/frame/mock.html`) is framed by the web client and nothing
/// else, runs only its own script, and may fetch and navigate to nothing: what it draws is another
/// author's page. The path names the file with its extension, because a path without one is a route of the
/// web client and is answered with the page that carries the write token. The `sandbox` directive gives it an
/// opaque origin even when a client frames it without the attribute: it only narrows. A `data:` source of sound is the
/// one thing besides images and fonts it may play (`media-src data:`); no network source is.
const MOCK_RELAY_PATH: &str = "frame/mock.html";
const MOCK_RELAY_POLICY: &str = "default-src 'none'; script-src 'self'; style-src 'unsafe-inline'; img-src data:; media-src data:; font-src data:; form-action 'none'; base-uri 'none'; frame-ancestors 'self'; sandbox allow-scripts";
/// Every feature a page can ask for is named and given to no one (a bare `()` is not a header a browser reads).
pub(super) const NO_PERMISSIONS: &str = "accelerometer=(), autoplay=(), camera=(), clipboard-read=(), clipboard-write=(), display-capture=(), fullscreen=(), geolocation=(), gyroscope=(), magnetometer=(), microphone=(), midi=(), payment=(), publickey-credentials-get=(), screen-wake-lock=(), usb=(), web-share=(), xr-spatial-tracking=()";
/// The page that draws a request's page (`web/public/frame/page.html`) is framed in the same way and runs
/// the page's own scripts, so its policy lets inline script and `eval` through, which the frame the page runs
/// in inherits: nothing in it names a host, a connection, a frame or a form, and the page's own policy narrows
/// it further. The libraries a page names reach it through the home node, put in the page by the web client,
/// so no host is listed. Every feature is given to no one, as for the mock's relay.
const PAGE_RELAY_PATH: &str = "frame/page.html";
const PAGE_RELAY_POLICY: &str = "default-src 'none'; script-src 'self' 'unsafe-inline' 'unsafe-eval'; style-src 'unsafe-inline'; img-src data: blob:; media-src data: blob:; font-src data:; connect-src 'none'; form-action 'none'; base-uri 'none'; frame-ancestors 'self'; sandbox allow-scripts";
const NOT_BUILT: &str = "<!doctype html><meta charset=\"utf-8\"><title>Agency</title><p>The web client is not built into this node. Run <code>npm run build</code> in <code>web/</code>, then rebuild the node.</p>";

fn content_type(path: &str) -> &'static str {
    match path.rsplit('.').next().unwrap_or("") {
        "html" => "text/html; charset=utf-8",
        "js" | "mjs" => "text/javascript; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "json" | "map" => "application/json",
        "webmanifest" => "application/manifest+json",
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "ico" => "image/x-icon",
        "woff2" => "font/woff2",
        "txt" => "text/plain; charset=utf-8",
        _ => "application/octet-stream",
    }
}

pub(crate) fn page_response(content_type: &str, body: Body) -> Response {
    response_with(content_type, body, PAGE_POLICY, PERMISSIONS_POLICY)
}

pub(super) fn response_with(
    content_type: &str,
    body: Body,
    content_security_policy: &str,
    permissions_policy: &str,
) -> Response {
    let mut response = (StatusCode::OK, body).into_response();
    let headers = response.headers_mut();
    for (name, value) in [
        ("content-type", content_type),
        ("content-security-policy", content_security_policy),
        ("x-content-type-options", "nosniff"),
        ("referrer-policy", "no-referrer"),
        ("permissions-policy", permissions_policy),
        ("cache-control", "no-store"),
    ] {
        headers.insert(
            name,
            HeaderValue::from_str(value).unwrap_or_else(|_| HeaderValue::from_static("")),
        );
    }
    response
}

/// The policy of a relay page by its path, when the path is one.
fn relay_policy(path: &str) -> Option<&'static str> {
    match path {
        MOCK_RELAY_PATH => Some(MOCK_RELAY_POLICY),
        PAGE_RELAY_PATH => Some(PAGE_RELAY_POLICY),
        _ => None,
    }
}

/// A built file under its own policy when it is the relay of a mock or of a page, under the page's otherwise.
fn file_response(path: &str, body: Body) -> Response {
    match relay_policy(path) {
        Some(policy) => response_with(content_type(path), body, policy, NO_PERMISSIONS),
        None => page_response(content_type(path), body),
    }
}

/// What the web client's build adds to the name of a file for its compressed twin (`web/vite/compressed.ts`).
const COMPRESSED_END: &str = ".gz";

/// Whether the build writes a compressed twin of this file: a script or a style sheet under `assets/`, which is the
/// same for everybody. What carries a token or anything of an account is never compressed, since the length of a
/// compressed answer tells about its content: neither the page's HTML nor an answer of the API comes this way.
fn has_twin(path: &str) -> bool {
    path.starts_with("assets/") && (path.ends_with(".js") || path.ends_with(".css"))
}

/// Whether the client says that it reads gzip: it names it, in any case of letters, and not with a weight of 0 (RFC
/// 9110, 12.5.3). A client that names only `*`, or sends no such header, gets the plain file, which each can read.
fn reads_gzip(headers: &HeaderMap) -> bool {
    headers
        .get_all(header::ACCEPT_ENCODING)
        .iter()
        .filter_map(|value| value.to_str().ok())
        .flat_map(|value| value.split(','))
        .any(|coding| {
            let mut parts = coding.split(';').map(str::trim);
            let is_gzip = parts
                .next()
                .is_some_and(|name| name.eq_ignore_ascii_case("gzip"));
            let is_refused = parts
                .filter_map(|part| part.split_once('='))
                .filter(|(name, _)| name.trim().eq_ignore_ascii_case("q"))
                .any(|(_, weight)| {
                    weight
                        .trim()
                        .parse::<f32>()
                        .is_ok_and(|weight| weight <= 0.0)
                });
            is_gzip && !is_refused
        })
}

/// A built file, compressed where it has a twin and the client reads it. Either way a file with a twin says that its
/// answer depends on what the client reads, so that a cache between them keeps the two apart.
fn built_file(api: &ClientApi, path: &str, headers: &HeaderMap) -> Option<Response> {
    // A twin has no address of its own.
    if path.ends_with(COMPRESSED_END) {
        return None;
    }
    let plain = api.assets.get(path)?;
    if !has_twin(path) {
        return Some(file_response(path, Body::from(plain.into_owned())));
    }
    let twin = reads_gzip(headers)
        .then(|| api.assets.get(&format!("{path}{COMPRESSED_END}")))
        .flatten();
    let is_compressed = twin.is_some();
    let mut response = file_response(path, Body::from(twin.unwrap_or(plain).into_owned()));
    let answer = response.headers_mut();
    answer.insert(header::VARY, HeaderValue::from_static("accept-encoding"));
    if is_compressed {
        answer.insert(header::CONTENT_ENCODING, HeaderValue::from_static("gzip"));
    }
    Some(response)
}

/// `index.html` with the write token in place of the built page's placeholder meta tag.
fn index_page(api: &ClientApi) -> Response {
    let Some(index) = api.assets.get("index.html") else {
        return page_response("text/html; charset=utf-8", Body::from(NOT_BUILT));
    };
    let filled = format!("content=\"{}\"", api.token);
    let page = String::from_utf8_lossy(&index).replacen(TOKEN_PLACEHOLDER, &filled, 1);
    page_response("text/html; charset=utf-8", Body::from(page))
}

/// A built file, or the page itself for any other path (the web client's own routes).
/// The extensions of the built client's own files.
const FILE_EXTENSIONS: [&str; 12] = [
    "html",
    "js",
    "mjs",
    "css",
    "json",
    "map",
    "webmanifest",
    "svg",
    "png",
    "ico",
    "woff2",
    "txt",
];

/// Whether a path names one of the built client's files rather than one of its routes: anything under
/// `assets/` or `icons/`, or a last part with a file's extension (`sw.js`, `manifest.webmanifest`).
fn is_file_path(path: &str) -> bool {
    let last = path.rsplit('/').next().unwrap_or(path);
    let has_file_extension = last
        .rsplit_once('.')
        .is_some_and(|(_, extension)| FILE_EXTENSIONS.contains(&extension));
    path.starts_with("assets/") || path.starts_with("icons/") || has_file_extension
}

/// A file of the built client, the page for one of its routes, or 404. A missing file is 404 and never
/// the page: the page carries the write token, and a cache that keeps answers by path (a service worker
/// asking for a file of an older build) must not keep it under a file's name.
pub(super) async fn page(State(api): Shared, uri: Uri, headers: HeaderMap) -> Response {
    let path = uri.path().trim_start_matches('/');
    let is_file =
        !path.is_empty() && path != "index.html" && !path.split('/').any(|part| part == "..");
    let file = is_file.then(|| built_file(&api, path, &headers)).flatten();
    match file {
        Some(response) => response,
        None if path.starts_with("api/") || path == "api" => {
            refuse(StatusCode::NOT_FOUND, "no such route")
        }
        None if is_file && is_file_path(path) => {
            let mut response = page_response("text/plain; charset=utf-8", Body::from("not found"));
            *response.status_mut() = StatusCode::NOT_FOUND;
            response
        }
        None => index_page(&api),
    }
}

#[cfg(test)]
mod tests {
    use super::{content_type, has_twin, reads_gzip};
    use axum::http::{header, HeaderMap, HeaderValue};

    #[test]
    fn serves_the_app_manifest_as_a_manifest() {
        assert_eq!(
            content_type("manifest.webmanifest"),
            "application/manifest+json"
        );
    }

    #[test]
    fn keeps_the_types_of_the_other_built_files() {
        assert_eq!(
            content_type("assets/index-abc.js"),
            "text/javascript; charset=utf-8"
        );
        assert_eq!(content_type("sw.js"), "text/javascript; charset=utf-8");
        assert_eq!(content_type("offline.css"), "text/css; charset=utf-8");
        assert_eq!(content_type("offline.html"), "text/html; charset=utf-8");
        assert_eq!(content_type("icons/icon-192.png"), "image/png");
        assert_eq!(content_type("icons/seal.svg"), "image/svg+xml");
        assert_eq!(content_type("unknown.bin"), "application/octet-stream");
    }

    /// The headers of a request whose client says this of what it reads, each on a line of its own.
    fn saying(lines: &[&'static str]) -> HeaderMap {
        lines
            .iter()
            .map(|line| (header::ACCEPT_ENCODING, HeaderValue::from_static(line)))
            .collect()
    }

    #[test]
    fn a_client_reads_gzip_only_when_it_names_it() {
        for lines in [
            &["gzip"] as &[&str],
            &["gzip, deflate, br, zstd"],
            &["br;q=1.0, GZIP ; q=0.5"],
            &["br", "gzip"],
            &["gzip;q=0.001"],
        ] {
            assert!(reads_gzip(&saying(lines)), "{lines:?}");
        }
        for lines in [
            &[] as &[&str],
            &[""],
            &["identity"],
            &["br, zstd"],
            &["*"],
            &["gzip;q=0"],
            &["gzip; Q=0.000, br"],
            &["xgzip"],
        ] {
            assert!(!reads_gzip(&saying(lines)), "{lines:?}");
        }
    }

    #[test]
    fn only_scripts_and_style_sheets_of_the_build_have_a_twin() {
        for path in ["assets/index-abc.js", "assets/index-abc.css"] {
            assert!(has_twin(path), "{path}");
        }
        for path in [
            "index.html",
            "assets/index.html",
            "assets/mark.svg",
            "sw.js",
            "offline.css",
            "frame/page.js",
            "icons/icon-192.png",
            "api/me",
        ] {
            assert!(!has_twin(path), "{path}");
        }
    }
}
