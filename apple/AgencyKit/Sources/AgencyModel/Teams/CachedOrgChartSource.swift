import AgencyAPI
import Foundation

/// What the tree of units reads from: the account and the teams through the shared cache, and what the node says of itself and the chart of people and agents
/// straight from the client.
public struct CachedOrgChartSource<Client: OrgChartSource>: OrgChartSource {
    private let cache: SnapshotCache
    private let client: Client

    public init(cache: SnapshotCache, client: Client) {
        self.cache = cache
        self.client = client
    }

    public func me() async throws -> Me { try await cache.me() }
    public func teamSnapshot(org: String, team: String) async throws -> TeamSnapshot { try await cache.teamSnapshot(org: org, team: team) }
    public func about() async throws -> About { try await client.about() }
    public func orgChart(org: String) async throws -> OrgChartAnswer { try await client.orgChart(org: org) }
}
