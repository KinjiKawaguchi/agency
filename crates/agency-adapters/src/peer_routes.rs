//! Where the node's tests connect for a node they name: a test's node keeps a URL that repeats on every run (the
//! fixtures, the signed documents and the node ids hold it) while it listens on a port the system hands out, so that
//! runs at once do not take each other's port. Only the connection changes: what is signed for the node, and the URL
//! in an error, still name the node as it was asked for.
//!
//! A release node has no routes: they are built only in this crate's tests and with `test-routes`, which only the
//! node's tests turn on, and a release build with that feature does not compile (`lib.rs`). `Default` is the only
//! way to have `PeerRoutes` there, and it sends every request to the URL it names.

/// The routes, empty but in the node's tests.
#[derive(Clone, Debug, Default)]
pub struct PeerRoutes {
    #[cfg(any(test, feature = "test-routes"))]
    pairs: Vec<(String, String)>,
}

#[cfg(any(test, feature = "test-routes"))]
impl PeerRoutes {
    /// Sends what is meant for the node at the first origin of a pair to the second.
    pub fn new(pairs: Vec<(String, String)>) -> Self {
        Self { pairs }
    }

    pub(crate) fn url(&self, node: &str, path: &str) -> String {
        let node = self
            .pairs
            .iter()
            .find(|(named, _)| named == node)
            .map_or(node, |(_, actual)| actual.as_str());
        format!("{node}{path}")
    }

    /// `error` naming the node's origin as it was asked for, not where the connection went.
    pub(crate) fn as_named(&self, error: reqwest::Error) -> reqwest::Error {
        let Some(sent_to) = error.url().map(reqwest::Url::to_string) else {
            return error;
        };
        let named = self.pairs.iter().find_map(|(named, actual)| {
            let rest = sent_to.strip_prefix(actual.as_str())?;
            rest.starts_with('/').then(|| format!("{named}{rest}"))
        });
        match named.and_then(|named| reqwest::Url::parse(&named).ok()) {
            Some(url) => error.with_url(url),
            None => error,
        }
    }
}

#[cfg(not(any(test, feature = "test-routes")))]
impl PeerRoutes {
    pub(crate) fn url(&self, node: &str, path: &str) -> String {
        format!("{node}{path}")
    }

    pub(crate) fn as_named(&self, error: reqwest::Error) -> reqwest::Error {
        error
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    async fn refused_at(url: &str) -> reqwest::Error {
        reqwest::Client::new().get(url).send().await.unwrap_err()
    }

    fn closed_port() -> u16 {
        let closed = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        closed.local_addr().unwrap().port()
    }

    #[test]
    fn a_named_node_is_connected_to_where_it_listens_and_any_other_where_it_is_named() {
        let routes = PeerRoutes::new(vec![(
            "http://127.0.0.1:7701".to_owned(),
            "http://127.0.0.1:41000".to_owned(),
        )]);
        assert_eq!(
            routes.url("http://127.0.0.1:7701", "/fed/v1/x"),
            "http://127.0.0.1:41000/fed/v1/x"
        );
        assert_eq!(
            routes.url("http://127.0.0.1:7702", "/fed/v1/x"),
            "http://127.0.0.1:7702/fed/v1/x"
        );
    }

    #[tokio::test]
    async fn an_error_names_the_node_as_it_was_asked_for() {
        let listens_at = format!("http://127.0.0.1:{}", closed_port());
        let named = "http://127.0.0.1:7701";
        let routes = PeerRoutes::new(vec![(named.to_owned(), listens_at.clone())]);
        let error = routes
            .as_named(refused_at(&routes.url(named, "/a")).await)
            .to_string();
        assert!(error.contains("http://127.0.0.1:7701/a"), "{error}");
        assert!(!error.contains(&listens_at), "{error}");
    }

    #[tokio::test]
    async fn an_error_for_another_port_that_begins_the_same_keeps_its_url() {
        let port = closed_port().to_string();
        let shorter = format!("http://127.0.0.1:{}", &port[..port.len() - 1]);
        let routes = PeerRoutes::new(vec![("http://127.0.0.1:1".to_owned(), shorter)]);
        let asked = format!("http://127.0.0.1:{port}/a");
        let error = routes.as_named(refused_at(&asked).await).to_string();
        assert!(error.contains(&asked), "{error}");
    }

    #[test]
    fn the_default_sends_every_request_where_it_is_named() {
        assert_eq!(
            PeerRoutes::default().url("http://127.0.0.1:7701", "/a"),
            "http://127.0.0.1:7701/a"
        );
    }
}
