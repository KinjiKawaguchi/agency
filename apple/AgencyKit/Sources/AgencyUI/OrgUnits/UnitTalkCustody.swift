#if canImport(SwiftUI)
import AgencyModel
import AgencyProtocol
import SwiftUI

/// The team whose writers the section says, where to read and send them, and how to have the org chart read again when the setting it shows may have changed.
struct TalkCustodyScope: Sendable {
    let store: TalkCustodyStore
    let org: String
    let team: String
    /// The setting as the chart says it; `nil` when the definition says nothing.
    let custody: [Custody]?
    let onChartStale: @MainActor @Sendable () -> Void
}

/// Above 「いまの動き」, for the owner of the org's root key on a team's unit (`web/src/pages/org-chart/ui/tabs/state/talk/OwnerTalkCustody.tsx`): who may write to the team's agents, and the button
/// that asks for it to change. A change that waits for the signature is approved in the inbox. Nothing is drawn for anyone else.
struct UnitTalkCustody: View {
    let scope: TalkCustodyScope

    /// How many changes the node took since this screen came up, for the haptic.
    @State private var changesTaken = 0

    private var store: TalkCustodyStore { scope.store }
    private var waiting: Bool? { store.waiting(org: scope.org, team: scope.team) }
    private var letsBrowsers: Bool { scope.custody?.contains(.browser) == true }

    var body: some View {
        let standing = store.standing(org: scope.org)
        if standing != .hidden {
            VStack(alignment: .leading, spacing: Theme.spacing) {
                Text(Ja.TalkCustody.title).font(.headline).wrapping().accessibilityAddTraits(.isHeader)
                switch standing {
                case .loading: SkeletonLines(lines: 1)
                case .unreadable(let why): FailedRegion(what: Ja.TalkCustody.title, why: why) { Task { await store.refresh(org: scope.org) } }
                case .shown: setting
                case .hidden: EmptyView()
                }
                Divider()
            }
            .haptic(trigger: changesTaken) { _, _ in .success }
            .haptic(trigger: store.failure(org: scope.org, team: scope.team)) { HapticMoment.failureAppeared(from: $0, to: $1) }
            // A change that stopped waiting was signed, refused or lapsed: the chart says which.
            .onChange(of: waiting != nil) { was, now in
                if was, !now { scope.onChartStale() }
            }
        }
    }

    @ViewBuilder
    private var setting: some View {
        Text(now).font(.subheadline).wrapping()
        if let waiting {
            VStack(alignment: .leading, spacing: 2) {
                Text(waiting ? Ja.TalkCustody.waitingBrowsers : Ja.TalkCustody.waitingHardware).font(.subheadline).wrapping()
                Text(Ja.UnitBudgetEditor.inInbox).font(.subheadline).foregroundStyle(.secondary).wrapping()
            }
            .notice(Theme.warning)
            .accessibilityElement(children: .combine)
        } else {
            if let failure = store.failure(org: scope.org, team: scope.team) { Text(failure).font(.subheadline).wrapping().notice(Theme.danger) }
            if !letsBrowsers { Text(Ja.TalkCustody.browserCaution).font(.subheadline).wrapping().notice(Theme.warning) }
            Button(letsBrowsers ? Ja.TalkCustody.onlyHardware : Ja.TalkCustody.letBrowsers) { Task { await send(!letsBrowsers) } }
                .buttonStyle(.bordered)
                .disabled(store.isSending(org: scope.org, team: scope.team) || store.isRefused(org: scope.org, team: scope.team))
        }
    }

    private var now: String {
        if scope.custody == nil { return Ja.TalkCustody.orgSaysNothing }
        return letsBrowsers ? Ja.TalkCustody.browsersToo : Ja.TalkCustody.hardwareOnly
    }

    /// Sends the change; the desk is read again at once, and the chart too when the key signed at once.
    private func send(_ browsers: Bool) async {
        guard let answer = await store.send(org: scope.org, team: scope.team, letsBrowsers: browsers) else { return }
        changesTaken += 1
        await store.refresh(org: scope.org)
        if case .changed = answer { scope.onChartStale() }
    }
}
#endif
