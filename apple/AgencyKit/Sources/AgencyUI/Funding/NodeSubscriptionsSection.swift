#if canImport(SwiftUI)
import AgencyAPI
import AgencyModel
import SwiftUI

/// The subscriptions of the home node, on the home node's page of the settings (`web` `NodeSubscriptions`): the heading stands from the start, the sources come when the node
/// has answered, each with its weekly and five-hour windows and what the pace says.
public struct NodeSubscriptionsSection: View {
    let store: NodeSubscriptionsStore

    public init(store: NodeSubscriptionsStore) { self.store = store }

    public var body: some View {
        NodeSubscriptionsContent(
            reading: store.reading, summaries: store.summaries(now: Date()), now: Date(), onTryAgain: { Task { await store.refresh() } }
        )
    }
}

/// The section without the store: only the part that depends on the node's answer is a skeleton, so the heading stays; a node that gives none says so, which is not drawn
/// while the node has not answered; a read that failed says why and can be asked again, and a refresh that failed leaves the sources that were shown.
struct NodeSubscriptionsContent: View {
    let reading: Reading<[Funding], String>
    let summaries: [FundingSummary]?
    let now: Date
    var onTryAgain: (() -> Void)?

    var body: some View {
        VStack(alignment: .leading, spacing: Theme.spacing) {
            Text(Ja.UnitBudget.subscriptions).font(.headline).accessibilityAddTraits(.isHeader)
            content
        }
    }

    @ViewBuilder
    private var content: some View {
        switch reading {
        case .loading, .partial:
            SkeletonCard().accessibilityLabel(Ja.Loading.loading)
        case .unreadable(let failures):
            if let first = failures.first { failure(first.why) }
        case .complete(let funding, let refreshFailed):
            if funding.isEmpty {
                Text(Ja.UnitBudget.noSubscriptions).font(.subheadline).foregroundStyle(.secondary).wrapping()
            } else if let summaries {
                ForEach(summaries, id: \.id) { FundingCard(source: $0, now: now) }
            }
            if let refreshFailed { failure(refreshFailed) }
        }
    }

    private func failure(_ why: String) -> some View {
        VStack(alignment: .leading, spacing: 6) {
            Text(Ja.Loading.couldNotLoad(Ja.UnitBudget.subscriptions, why: why)).font(.subheadline).foregroundStyle(Theme.danger).wrapping()
            if let onTryAgain { Button(Ja.Loading.tryAgain, action: onTryAgain).buttonStyle(.bordered).font(.subheadline) }
        }
        .notice(Theme.danger)
    }
}
#endif
