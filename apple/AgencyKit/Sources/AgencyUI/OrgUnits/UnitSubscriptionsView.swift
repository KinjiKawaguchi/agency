#if canImport(SwiftUI)
import AgencyAPI
import AgencyModel
import SwiftUI

/// The subscriptions the unit's teams run on, by node, the home node first (`web` `Subscriptions`). A node that is read shows its weekly windows; one that could not be reached says so and
/// can be read again, and is never drawn as empty cards; one that does not show its usage, or does not offer the read, says that in its own sentence.
struct UnitSubscriptionsView: View {
    let nodes: [SubscriptionNode]
    let now: Date
    let onTryAgain: () -> Void

    var body: some View {
        VStack(alignment: .leading, spacing: 16) {
            ForEach(nodes) { node in
                VStack(alignment: .leading, spacing: 8) {
                    head(node)
                    content(node)
                }
            }
        }
    }

    private func head(_ node: SubscriptionNode) -> some View {
        HStack(alignment: .firstTextBaseline, spacing: 8) {
            Text(node.isHome ? Ja.UnitBudget.thisNode : node.label).font(.subheadline.weight(.semibold)).fixedSize(horizontal: false, vertical: true)
            Text(status(node.status)).font(.caption).foregroundStyle(.secondary).fixedSize(horizontal: false, vertical: true)
        }
    }

    private func status(_ status: SubscriptionNode.Status) -> String {
        switch status {
        case .home: Ja.UnitBudget.home
        case .readableLess: Ja.UnitBudget.readableLess
        case .unreadable: Ja.UnitBudget.unreadable
        case .notShared: Ja.UnitBudget.notShared
        case .notSupported: Ja.UnitBudget.notSupported
        }
    }

    @ViewBuilder
    private func content(_ node: SubscriptionNode) -> some View {
        switch node.body {
        case .cards(let cards): ForEach(cards) { SubscriptionCardView(card: $0, now: now) }
        case .noSubscriptions: Text(Ja.UnitBudget.noSubscriptions).font(.subheadline).foregroundStyle(.secondary).wrapping()
        case .notShown: Text(Ja.UnitBudget.notShown).font(.subheadline).foregroundStyle(.secondary).wrapping()
        case .cannotShare(let release): Text(Ja.UnitBudget.cannotShare(release)).font(.subheadline).foregroundStyle(.secondary).wrapping()
        case .unreachable:
            HStack(spacing: 8) {
                Text(Ja.UnitBudget.couldNotRead).font(.subheadline).wrapping()
                Spacer(minLength: 0)
                Button(action: onTryAgain) { Image(systemName: "arrow.clockwise") }.accessibilityLabel(Ja.Loading.tryAgain)
            }
            .notice(Theme.warning)
        }
    }
}

/// One subscription: its name and kind, the weekly window's bar with the line to watch where the node gives one, the one fact of the pace and the reset under it, and the other
/// subscriptions the node says it is the same as.
private struct SubscriptionCardView: View {
    let card: SubscriptionCard
    let now: Date

    var body: some View {
        VStack(alignment: .leading, spacing: 10) {
            HStack(alignment: .firstTextBaseline, spacing: 8) {
                Text(card.label).font(.subheadline.weight(.semibold)).wrapping()
                Spacer(minLength: 0)
                Text(Ja.Funding.kind(card.kind)).font(.caption).foregroundStyle(.secondary).fixedSize()
            }
            if let window = card.window {
                WindowView(window: window, isOtherNode: card.isOtherNode, now: now)
            } else {
                Text(Ja.Funding.unknownUsage).font(.subheadline).foregroundStyle(.secondary).wrapping()
            }
            ForEach(card.same) { one in
                Label(Ja.Funding.same(one.source, one.node), systemImage: "link").font(.footnote).foregroundStyle(.secondary).wrapping()
                    .accessibilityHint(Ja.Funding.sameTitle)
            }
        }
        .card()
    }
}

private struct WindowView: View {
    let window: SubscriptionCard.Window
    let isOtherNode: Bool
    let now: Date

    private var used: String { JaFormat.percent(Double(window.used)) }
    private var name: String { Ja.Funding.window(.sevenDay) }

    var body: some View {
        VStack(alignment: .leading, spacing: 6) {
            HStack(alignment: .firstTextBaseline, spacing: 8) {
                Text(name).font(.subheadline.weight(.semibold))
                Text(used).font(.subheadline).monospacedDigit()
            }
            bar
            if window.isStale {
                Text(Ja.Funding.stale(name)).font(.footnote).foregroundStyle(.secondary).wrapping()
            } else {
                facts
            }
        }
    }

    private var bar: some View {
        let threshold = window.threshold.map { JaFormat.percent(Double($0)) }
        return GaugeBar(
            fraction: Double(window.used) / 100, fill: .accentColor,
            marks: marks,
            start: JaFormat.percent(0), end: Ja.UnitBudget.allowance,
            spoken: threshold.map { Ja.UnitBudget.thresholdLabel(used, $0) } ?? Ja.UnitBudget.usageLabel(used)
        )
    }

    /// The line to watch, where the node gives one.
    private var marks: [GaugeBar.Mark] {
        guard let threshold = window.threshold else { return [] }
        return [GaugeBar.Mark(fraction: Double(threshold) / 100, name: Ja.UnitBudget.threshold(JaFormat.percent(Double(threshold))), color: Theme.warning)]
    }

    private var facts: some View {
        VStack(alignment: .leading, spacing: 2) {
            if let pace = window.pace.flatMap(Ja.Funding.pace) {
                Text(pace.text).font(.footnote).foregroundStyle(Theme.warning).wrapping().accessibilityHint(pace.hint)
            }
            Text(reset).font(.footnote).foregroundStyle(.secondary).wrapping()
        }
    }

    /// Another node's clock is not ours, so its reset has no time left said.
    private var reset: String {
        let when = JaFormat.dateTime(window.resetsAt)
        return isOtherNode ? Ja.Funding.resets(when) : Ja.Funding.resetsIn(when, JaFormat.remaining(until: window.resetsAt, now: now))
    }
}
#endif
