#if canImport(SwiftUI)
import AgencyAPI
import AgencyModel
import SwiftUI

/// The agents the owner may talk to, newest conversation first. The screen only places what `TalkStore` says: a skeleton until the node has
/// answered, its failure when it fails, and "no agent takes messages" only when no team was left unread.
struct TalkPage: View {
    let store: TalkStore
    let onOpen: (TalkTarget) -> Void
    let onSignInAgain: () -> Void

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: Theme.spacing) {
                banner
                if store.hasAnswered { TalkContent(store: store, onOpen: onOpen) }
            }
            .padding(Theme.gutter)
        }
        .refreshable { await store.refresh() }
        .polling { await store.refresh() }
    }

    @ViewBuilder
    private var banner: some View {
        if store.needsSignIn {
            VStack(alignment: .leading, spacing: 8) {
                Text(Ja.Desk.signInEnded).font(.subheadline).wrapping()
                Button(Ja.Desk.signInAgain, action: onSignInAgain).buttonStyle(.borderedProminent)
            }
            .card()
        } else if case .failed(let reason) = store.loading {
            FailedRegion(what: Ja.Talk.title, why: reason) { Task { await store.refresh() } }.card()
        } else if !store.hasAnswered {
            ForEach(0..<3, id: \.self) { _ in SkeletonCard() }
        }
    }
}

/// What the list says once the node has answered: the teams it could not read, "no agent takes messages", and the agents. The content only.
struct TalkContent: View {
    let store: TalkStore
    let onOpen: (TalkTarget) -> Void

    var body: some View {
        VStack(alignment: .leading, spacing: Theme.spacing) {
            content
        }
    }

    @ViewBuilder
    private var content: some View {
        Text(Ja.Talk.title).font(.title3.weight(.semibold)).wrapping()
        if !store.unavailable.isEmpty {
            VStack(alignment: .leading, spacing: 4) {
                Text(Ja.Talk.teamsMissing).font(.subheadline)
                ForEach(store.unavailable, id: \.self) { Text("\($0.org) / \($0.team)").font(.footnote).wrapping() }
            }
            .padding(.leading, 8)
            .overlay(alignment: .leading) { Rectangle().fill(Theme.warning).frame(width: 3) }
        }
        if store.saysNobodyTakesMessages {
            Text(Ja.Talk.empty).font(.subheadline).foregroundStyle(.secondary).wrapping()
        }
        ForEach(store.agents) { agent in
            Button { onOpen(TalkTarget(agent)) } label: { TalkRow(agent: agent) }.buttonStyle(.plain)
        }
    }
}

/// One agent of the list: its face, label and team, what the team's runtime says it is doing, and when its conversation last moved.
struct TalkRow: View {
    let agent: TalkableAgent

    var body: some View {
        HStack(alignment: .top, spacing: Theme.spacing) {
            Face(label: agent.label, kind: .agent)
            VStack(alignment: .leading, spacing: 4) {
                HStack(alignment: .firstTextBaseline, spacing: 6) {
                    ExpandableTitle(text: agent.label)
                    if let state = Ja.Talk.state(agent.state?.rawValue) { Tag(text: state, color: .secondary) }
                    if agent.isAwaitingReply { Tag(text: Ja.Talk.awaitingReply, color: Color.accentColor) }
                }
                Text(Ja.Talk.team(agent.teamLabel)).font(.footnote).foregroundStyle(.secondary).wrapping()
                Text(agent.last.map { JaFormat.dateTime($0.at.date) } ?? Ja.Talk.noConversation).font(.caption).foregroundStyle(.secondary)
            }
            Spacer(minLength: 0)
            Image(systemName: "chevron.right").font(.caption.weight(.bold)).foregroundStyle(.secondary).padding(.top, 6).accessibilityHidden(true)
        }
        .card()
        .accessibilityElement(children: .combine)
    }
}
#endif
