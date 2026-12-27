import AgencyAPI
import AgencyProtocol
import Foundation

/// What the 予算 tab says of the subscriptions the unit's teams run on (`web/src/pages/org-chart/ui/tabs/budget/Subscriptions.tsx`, `budgetModel.ts`, `SubscriptionCard.tsx`): the nodes the unit's teams run
/// on, each with what the home node could read of its funding. The node says what each node is and which cards report the same subscription; the app compares nothing by hand.
public struct SubscriptionNode: Equatable, Sendable, Identifiable {
    /// The line beside the node's name.
    public enum Status: Equatable, Sendable { case home, readableLess, unreadable, notShared, notSupported }

    public enum Body: Equatable, Sendable {
        case cards([SubscriptionCard])
        /// The node was read and has no subscription to show.
        case noSubscriptions
        /// There is nothing to show and it can be read again.
        case unreachable
        case notShown
        case cannotShare(release: String)
    }

    public let origin: String
    public let label: String
    public let isHome: Bool
    public let status: Status
    public let body: Body

    public var id: String { origin }
}

/// One subscription: its weekly window with what the pace says of it, and the cards of other nodes the node says report the same subscription.
public struct SubscriptionCard: Equatable, Sendable, Identifiable {
    public struct Same: Equatable, Sendable, Identifiable {
        public let node: String
        public let source: String
        public var id: String { "\(node)/\(source)" }
    }

    /// The one fact of the pace under the bar.
    public enum Pace: Equatable, Sendable {
        /// Past the line to watch.
        case over(threshold: Int)
        case reachesThreshold(percent: Int, at: Date)
        case reachesLimit(at: Date)
        /// About this much at the reset, if the pace so far holds.
        case expected(percent: Double)
        case noPace
        /// A window that is full says none.
        case none
    }

    public struct Window: Equatable, Sendable {
        public let used: Int
        /// Where the home node puts the line to watch; only the home node gives one.
        public let threshold: Int?
        public let resetsAt: Date
        /// The reading is from before the reset and says nothing of the window now.
        public let isStale: Bool
        /// `nil` when there is nothing to project from: a stale reading, or a window of no length.
        public let pace: Pace?
    }

    public let id: String
    public let label: String
    public let kind: Funding.Kind
    /// The weekly window; `nil` when the node gave none, which is not a window of 0.
    public let window: Window?
    public let same: [Same]
    public let isOtherNode: Bool
}

public enum UnitSubscriptions {
    /// The nodes the unit's teams (the unit's own and every unit below it that has one) run on, in the order the node gives them.
    public static func nodes(of unit: String, in tree: UnitTree, funding: OrgFunding, now: Date) -> [SubscriptionNode] {
        let origins = Set(UnitTasksScope.teams(of: unit, in: tree).compactMap { tree.units[$0]?.team?.node }.map(origin(of:)))
        return funding.funding.nodes.filter { origins.contains(origin(of: $0.origin)) }.map { node(of: $0, in: funding, now: now) }
    }

    /// An origin as a browser writes it (`URL.origin`): lower case, and without a port the scheme has by default; text that is not an address as it is.
    static func origin(of text: String) -> String {
        guard let parts = URLComponents(string: text), let scheme = parts.scheme?.lowercased(), let host = parts.host?.lowercased() else { return text }
        let isDefault = (scheme == "https" && parts.port == 443) || (scheme == "http" && parts.port == 80)
        return "\(scheme)://\(host)" + (parts.port.flatMap { isDefault ? nil : ":\($0)" } ?? "")
    }

    private static func node(of node: NodeFunding, in funding: OrgFunding, now: Date) -> SubscriptionNode {
        let status: SubscriptionNode.Status
        let body: SubscriptionNode.Body
        switch node.state {
        case .read(let sources):
            status = node.isHome ? .home : .readableLess
            let cards = sources.filter { $0.kind == .subscription }.map { card(of: $0, on: node, in: funding, now: now) }
            body = cards.isEmpty ? .noSubscriptions : .cards(cards)
        case .unreachable:
            status = node.isHome ? .home : .unreadable
            body = .unreachable
        case .notShown:
            status = node.isHome ? .home : .notShared
            body = .notShown
        case .notOffered(let release):
            status = node.isHome ? .home : .notSupported
            body = .cannotShare(release: release)
        }
        return SubscriptionNode(origin: node.origin, label: node.label, isHome: node.isHome, status: status, body: body)
    }

    private static func card(of source: FundingSource, on node: NodeFunding, in funding: OrgFunding, now: Date) -> SubscriptionCard {
        // A source id is local to its node: only the home node may use the home thresholds.
        let threshold = node.isHome ? funding.thresholds.first { $0.source == source.id }?.sevenDayThreshold : nil
        return SubscriptionCard(
            id: source.id, label: source.label, kind: source.kind,
            window: source.windows.first { $0.name == .sevenDay }.map { window(of: $0, threshold: threshold, now: now) },
            same: same(as: source, in: funding), isOtherNode: !node.isHome
        )
    }

    /// The cards the node says report the same subscription, named as the overview names them: the other node's label from this node's records, and the source's label when that node's
    /// sources were read, else the ids the node gave.
    static func same(as source: FundingSource, in funding: OrgFunding) -> [SubscriptionCard.Same] {
        source.sameAs.map { one in
            let node = funding.funding.nodes.first { $0.origin == one.origin }
            var other: FundingSource?
            if case .read(let sources)? = node?.state { other = sources.first { $0.id == one.source } }
            // The ids the node gave are drawn only when it is not one this answer names, and then as a label is.
            return SubscriptionCard.Same(node: node?.label ?? NodeLabel.shown(one.origin), source: other?.label ?? NodeLabel.shown(one.source))
        }
    }

    private static func window(of reading: UsageWindow, threshold: Int?, now: Date) -> SubscriptionCard.Window {
        let isStale = reading.resetsAt.date <= now
        let forecast = isStale ? nil : WindowForecast(reading: reading, now: now)
        return SubscriptionCard.Window(
            used: reading.utilization, threshold: threshold, resetsAt: reading.resetsAt.date, isStale: isStale,
            pace: forecast.map { pace(of: $0, used: reading.utilization, threshold: threshold) }
        )
    }

    /// The one fact of the pace: past the threshold, when it is reached, when the limit is, about what the reset brings, or that there is no pace yet. A window that is full says none.
    private static func pace(of forecast: WindowForecast, used: Int, threshold: Int?) -> SubscriptionCard.Pace {
        if let threshold, used > threshold { return .over(threshold: threshold) }
        if let threshold, let at = forecast.reaches(percent: Double(threshold)) { return .reachesThreshold(percent: threshold, at: at) }
        if used >= 100 { return .none }
        if let hitAt = forecast.hitAt { return .reachesLimit(at: hitAt) }
        switch forecast.hasPace {
        case true?: return .expected(percent: forecast.projectedAtReset)
        case false?: return .noPace
        case nil: return .none
        }
    }
}

/// Whether the subscriptions are told on a unit's 予算 tab: not where the node does not offer them or the viewer is not the owner, and not for a unit whose teams spent $0, where who pays
/// for it says nothing. A spend that was not read is not 0.
public enum UnitSubscriptionsAccess {
    public static func isShown(funding: TabAccess, spend: TeamSpendStore.Read) -> Bool {
        guard funding != .none else { return false }
        guard case .ready(let readings) = spend else { return true }
        return UnitSpend.of(readings).amount != 0
    }
}
