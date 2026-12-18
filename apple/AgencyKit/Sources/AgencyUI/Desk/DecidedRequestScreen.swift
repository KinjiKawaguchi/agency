#if canImport(SwiftUI)
import AgencyModel
import SwiftUI

/// A recent decision, opened: the request it answered as it was when it was decided, read only, with the option chosen marked and the words sent with it. Nothing here
/// decides or sends.
struct DecidedRequestScreen: View {
    let store: DeskStore
    let decisionID: String
    var layout: InboxLayout = .phone
    @State private var reading: DecidedReading?

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: Theme.spacing) { content }
                .padding(Theme.gutter)
        }
        .task(id: decisionID) {
            reading = nil
            reading = await store.readDecision(id: decisionID)
        }
    }

    @ViewBuilder
    private var content: some View {
        switch reading {
        case nil:
            InboxSkeleton(holdsFilterBand: false)
        case .missing?:
            Text(Ja.InboxItem.Decided.missing).font(.subheadline).foregroundStyle(.secondary).wrapping()
        case .unreadable(let reason)?:
            Text(Ja.InboxItem.Decided.unreadable(reason)).font(.subheadline).foregroundStyle(Theme.danger).wrapping()
        case .read(let decided)?:
            head(decided)
            DecidedBoxView(decided: decided)
            if let item = decided.item {
                request(item)
            } else {
                Text(Ja.InboxItem.Decided.noRequest).font(.footnote).foregroundStyle(.secondary).wrapping()
            }
        }
    }

    /// What kind of reading this is, when it was decided and, when the node refused it, that it was not taken; the title only when the request itself, which draws its own, is not kept.
    private func head(_ decided: DecidedRequest) -> some View {
        VStack(alignment: .leading, spacing: 6) {
            HStack(spacing: 8) {
                Tag(text: decided.isRefused ? Ja.InboxItem.decidedFailed : Ja.InboxItem.Decided.tag, color: decided.isRefused ? Theme.warning : .accentColor)
                PlaceTag(text: Ja.Paper.team(org: decided.entry.org, team: decided.entry.team))
            }
            if decided.item == nil {
                AuthoredText(text: decided.title).font(.title2.bold()).multilineTextAlignment(.leading).wrapping()
            }
            Text(Ja.InboxItem.Decided.decidedAt(Ago.text(from: decided.entry.decidedAt.date, now: Date()))).font(.footnote).foregroundStyle(.secondary).wrapping()
            if case .refused(let message) = decided.entry.state { Text(message).font(.footnote).foregroundStyle(Theme.warning).wrapping() }
        }
    }

    private func request(_ item: DeskItem) -> some View {
        RequestDetail(
            item: item, draft: DeskDraft(), status: .idle, now: Date(), showsExplanation: store.listsRichRequests, layout: layout, showsAnswer: false,
            onText: { _ in }, onPick: { _ in }, onDecide: {}, onComment: {}
        )
    }
}
#endif
