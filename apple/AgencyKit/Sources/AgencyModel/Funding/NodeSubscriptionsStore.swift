import AgencyAPI
import Foundation
import Observation

/// Where the home node's funding is read from: the account read, `GET /api/me`. `NodeClient` is the real one.
public protocol NodeFundingSource: Sendable {
    func me() async throws -> Me
}

extension NodeClient: NodeFundingSource {}

/// The subscriptions the home node runs on, for the home node's page of the settings (`web` `NodeSubscriptions`): each source the node gives, with its windows.
///
/// Nothing is said of the count until the node has answered: `loading` is not "none". A refresh that fails leaves the sources that were read, with its reason.
@MainActor
@Observable
public final class NodeSubscriptionsStore {
    public private(set) var reading: Reading<[Funding], String> = .loading

    @ObservationIgnored private let source: any NodeFundingSource
    @ObservationIgnored private let flight = SingleFlight()

    public init(source: any NodeFundingSource) {
        self.source = source
    }

    /// The sources with their windows, the weekly one first, as the page draws them; `nil` until the node has answered.
    public func summaries(now: Date = Date()) -> [FundingSummary]? {
        reading.whole.map { $0.map { FundingSummary(funding: $0, now: now) } }
    }

    /// Reads again. A read already running is waited for, not repeated.
    public func refresh() async {
        await flight.run { await self.read() }
    }

    private func read() async {
        do {
            reading = .complete(try await source.me().funding)
        } catch where DeskStore.isCancelled(error) {
            // A read that was cancelled says nothing: what was there stays.
        } catch {
            let reason = DeskStore.reason(error)
            reading = reading.whole.map { .complete($0, refreshFailed: reason) } ?? .unreadable(failures: [ReadFailure(why: reason)])
        }
    }
}
