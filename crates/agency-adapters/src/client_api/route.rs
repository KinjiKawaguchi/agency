//! A route of the Client API, declared once beside the handlers that serve it: its method, its path, and who
//! besides the owner may reach it and whether a client may report its timing. The guard's tables, the routes
//! a client may report and `testdata/route-templates.json` are read off these declarations, so a route is
//! added in one place.
use agency_proto::refusal::RefusalCode;

/// One route behind the guard: `method` and `path` as the router has them (`{org}`, `{team}`, `{id}` and
/// `{token}` stand for one segment each).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Route {
    pub method: &'static str,
    pub path: &'static str,
    is_for_guests: bool,
    is_for_claimants: bool,
    is_reported: bool,
    is_for_local_agents: bool,
    owner_refusal: Option<&'static str>,
    write_refusal: Option<RefusalCode>,
}

impl Route {
    const fn new(method: &'static str, path: &'static str) -> Self {
        Self {
            method,
            path,
            is_for_guests: false,
            is_for_claimants: false,
            is_reported: false,
            is_for_local_agents: false,
            owner_refusal: None,
            write_refusal: None,
        }
    }

    pub const fn get(path: &'static str) -> Self {
        Self::new("GET", path)
    }

    pub const fn post(path: &'static str) -> Self {
        Self::new("POST", path)
    }

    pub const fn put(path: &'static str) -> Self {
        Self::new("PUT", path)
    }

    pub const fn delete(path: &'static str) -> Self {
        Self::new("DELETE", path)
    }

    /// The same route, which a guest may reach too (`guests`), scoped to its member in the handler.
    pub const fn for_guests(self) -> Self {
        Self {
            is_for_guests: true,
            ..self
        }
    }

    /// The same route, which a claimant may reach too (`claimants`).
    pub const fn for_claimants(self) -> Self {
        Self {
            is_for_claimants: true,
            ..self
        }
    }

    /// The same route, whose timing a client may report (`POST /api/telemetry`).
    pub const fn reported(self) -> Self {
        Self {
            is_reported: true,
            ..self
        }
    }

    /// The same route, which only the node's owner reaches (`owners`): anyone else is refused with 403 and
    /// `refusal`, a read too. Such a route is for no guest and no claimant.
    /// A write an agent of this node's machine makes through `agency mcp` (agency#1167): admitted over loopback with
    /// the write token even on a node with a sign-in, where every other loopback write is refused. It acts as one
    /// agent of a team, never as the owner.
    pub const fn for_local_agents(self) -> Self {
        Self {
            is_for_local_agents: true,
            ..self
        }
    }

    /// The same route, whose 403 for someone signed in as another than the node's owner carries `code`, so that a client
    /// does not send the write again.
    pub const fn refused_with(self, code: RefusalCode) -> Self {
        Self {
            write_refusal: Some(code),
            ..self
        }
    }

    pub fn write_refusal(&self) -> Option<RefusalCode> {
        self.write_refusal
    }

    pub fn is_for_local_agents(&self) -> bool {
        self.is_for_local_agents
    }

    pub const fn owner_only(self, refusal: &'static str) -> Self {
        Self {
            owner_refusal: Some(refusal),
            ..self
        }
    }

    /// The words anyone but the owner is refused with, for a route only the owner reaches.
    pub fn owner_refusal(&self) -> Option<&'static str> {
        self.owner_refusal
    }

    pub fn is_for_guests(&self) -> bool {
        self.is_for_guests
    }

    pub fn is_for_claimants(&self) -> bool {
        self.is_for_claimants
    }

    pub fn is_reported(&self) -> bool {
        self.is_reported
    }

    /// `<method> <path>`, the name a client gives the route in a report.
    pub fn template(&self) -> String {
        format!("{} {}", self.method, self.path)
    }

    /// `(method, path)`, as the tests that walk the routes take them.
    pub fn pair(&self) -> (&'static str, &'static str) {
        (self.method, self.path)
    }
}

#[cfg(test)]
mod tests {
    use super::Route;

    #[test]
    fn a_route_is_reached_by_the_owner_alone_until_it_says_otherwise() {
        let plain = Route::get("/api/me");
        assert!(!plain.is_for_guests() && !plain.is_for_claimants() && !plain.is_reported());
        let marked = Route::post("/api/claim").for_claimants().reported();
        assert!(marked.is_for_claimants() && marked.is_reported() && !marked.is_for_guests());
        assert!(Route::delete("/api/x").for_guests().is_for_guests());
        assert_eq!(marked.template(), "POST /api/claim");
        assert_eq!(marked.pair(), ("POST", "/api/claim"));
    }
}
