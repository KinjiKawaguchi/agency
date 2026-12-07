//! Where the node's tests connect for a node they name: a test's node keeps a URL that repeats on every run (the
//! fixtures, the signed documents and the node ids hold it) while it listens on a port the system hands out, so that
//! runs at once do not take each other's port. Only the connection changes: what is signed for the node still names the
//! node as it was asked for.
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
}

#[cfg(not(any(test, feature = "test-routes")))]
impl PeerRoutes {
    pub(crate) fn url(&self, node: &str, path: &str) -> String {
        format!("{node}{path}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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

    #[test]
    fn the_default_sends_every_request_where_it_is_named() {
        assert_eq!(
            PeerRoutes::default().url("http://127.0.0.1:7701", "/a"),
            "http://127.0.0.1:7701/a"
        );
    }
}
