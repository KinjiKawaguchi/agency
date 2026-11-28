import AgencyAPI
import Foundation

/// What the org chart reads from: the account and the teams through the shared cache, and the orgs' definitions
/// straight from the client, as are what the node says of itself and the chart of people and agents.
public struct CachedOrgChartSource<Client: OrgChartSource>: OrgChartSource {
    private let cache: SnapshotCache
    private let client: Client

    public init(cache: SnapshotCache, client: Client) {
        self.cache = cache
        self.client = client
    }

    public func me() async throws -> Me { try await cache.me() }
    public func teamSnapshot(org: String, team: String) async throws -> TeamSnapshot { try await cache.teamSnapshot(org: org, team: team) }
    public func orgDefinition(org: String) async throws -> OrgDefinition { try await client.orgDefinition(org: org) }
    public func about() async throws -> About { try await client.about() }
    public func orgChart(org: String) async throws -> OrgChartAnswer { try await client.orgChart(org: org) }
}
