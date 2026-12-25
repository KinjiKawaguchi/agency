extension NodeClient {
    /// What each agent of a team plans and does. A node that does not list `timelines` answers 404; an answerer of the org is told 403.
    public func timelines(org: String, team: String) async throws -> Timelines {
        try await get("/api/orgs/\(Self.segment(org))/teams/\(Self.segment(team))/timelines")
    }
}
