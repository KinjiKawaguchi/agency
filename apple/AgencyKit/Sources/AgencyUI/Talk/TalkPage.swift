#if canImport(SwiftUI)
import AgencyAPI
import AgencyModel
import SwiftUI

/// The agents the owner may talk to, newest conversation first. The screen only places what `TalkStore` says: the heading and bars of the rows until the node has answered, its
/// failure when it fails, the teams it could not read, "no agent takes messages" only when no team was left unread, and the agents.
struct TalkPage: View {
    let store: TalkStore
    /// The conversation open beside the list, which its row marks; `nil` marks none (a phone shows the list alone).
    var openTarget: TalkTarget?
    let onOpen: (TalkTarget) -> Void
    let onSignInAgain: () -> Void

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: Theme.spacing) {
                Text(Ja.Talk.title).font(.title3.weight(.semibold)).wrapping()
                TalkBanner(store: store, onSignInAgain: onSignInAgain)
                if store.hasRead { TalkContent(store: store, openTarget: openTarget, onOpen: onOpen) }
            }
            .padding(Theme.gutter)
        }
        .refreshable { await store.refresh() }
        .polling { await store.refresh() }
    }
}

/// What stands under the heading until the node has answered, or when it could not: the shape of the rows while it is read, its failure with a way to try again, and the sign-in
/// that ended with the way to sign in again.
struct TalkBanner: View {
    let store: TalkStore
    let onSignInAgain: () -> Void

    var body: some View {
        if store.needsSignIn {
            VStack(alignment: .leading, spacing: 8) {
                Text(Ja.Desk.signInEnded).font(.subheadline).wrapping()
                Button(Ja.Desk.signInAgain, action: onSignInAgain).buttonStyle(.borderedProminent)
            }
            .card()
        } else if let reason = store.failureReason {
            FailedRegion(what: Ja.Talk.title, why: reason) { Task { await store.refresh() } }.card()
        } else if !store.hasRead {
            TalkRowsLoading()
        }
    }
}

/// The shape of the rows while the list is read: a face and two lines each, with nothing counted and no tool until the node has answered.
struct TalkRowsLoading: View {
    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            ForEach(0..<3, id: \.self) { _ in
                HStack(spacing: Theme.spacing) {
                    Circle().fill(Color.primary.opacity(0.14)).frame(width: Face.Size.large.points, height: Face.Size.large.points)
                    SkeletonLines(lines: 2)
                }
                .padding(.vertical, 10)
                .overlay(alignment: .bottom) { Theme.hairline.frame(height: 1) }
            }
        }
        .accessibilityElement(children: .ignore)
        .accessibilityLabel(Ja.Talk.reading)
    }
}

/// What the list says once the node has answered: the teams it could not read, "no agent takes messages", and the agents under their tools. The numbers at the head are not
/// shown while a team is missing: its agents are not in the list, so they would be a floor that looks like the count.
struct TalkContent: View {
    let store: TalkStore
    let openTarget: TalkTarget?
    let onOpen: (TalkTarget) -> Void
    @State private var filter: TalkListFilter

    /// - Parameters:
    ///   - openTarget: the conversation open beside the list; its row is marked, if the filter leaves it.
    ///   - filter: what narrows the list when the screen first draws; none, for the viewer who has chosen nothing.
    init(store: TalkStore, openTarget: TalkTarget? = nil, onOpen: @escaping (TalkTarget) -> Void, filter: TalkListFilter = .none) {
        self.store = store
        self.openTarget = openTarget
        self.onOpen = onOpen
        _filter = State(initialValue: filter)
    }

    var body: some View {
        VStack(alignment: .leading, spacing: Theme.spacing) {
            if !store.unavailable.isEmpty {
                VStack(alignment: .leading, spacing: 4) {
                    Text(Ja.Talk.teamsMissing).font(.subheadline).wrapping()
                    ForEach(store.unavailable, id: \.self) { Text(Ja.Talk.missing(org: $0.org, team: $0.team)).font(.footnote).wrapping() }
                }
                .padding(.leading, 8)
                .overlay(alignment: .leading) { Theme.warning.frame(width: Theme.ruleWidth) }
            }
            if store.saysNobodyTakesMessages {
                Text(Ja.Talk.empty).font(.subheadline).foregroundStyle(.secondary).wrapping()
            } else if !store.agents.isEmpty {
                list
            }
        }
    }

    @ViewBuilder
    private var list: some View {
        // With the node's search the words are the node's to match (its rows, or the ones shown before while it has not answered); without it the names and teams are matched here.
        let named = store.search.rows(listed: store.agents)
        let shown = TalkList.shown(store.agents, named: named, by: filter)
        let isNodeSearch = named != nil
        TalkListHead(
            agents: store.agents, shown: shown, unread: TalkList.totalUnread(store.agents, unavailable: store.unavailable), filter: $filter, showsCounts: store.unavailable.isEmpty,
            isNodeSearch: isNodeSearch
        )
        .onChange(of: filter.query, initial: true) { _, typed in store.search.update(typed: typed, isOffered: store.offersSearch) }
        .onChange(of: store.offersSearch) { _, offered in store.search.update(typed: filter.query, isOffered: offered) }
        if isNodeSearch { TalkSearchLine(search: store.search) }
        if shown.isEmpty && !store.search.isPending {
            Text(Ja.Talk.Head.noMatch).font(.subheadline).foregroundStyle(.secondary).wrapping()
        } else {
            let now = Date()
            VStack(alignment: .leading, spacing: 0) {
                ForEach(shown) { agent in
                    Button { onOpen(TalkTarget(agent)) } label: {
                        TalkRow(agent: agent, words: TalkRowWords(of: agent, now: now), isOpen: TalkTarget(agent) == openTarget)
                    }
                        .buttonStyle(.plain)
                        // The row keeps its inset inside, so that the rule of the open row has room, and its words stay where the heading's are.
                        .padding(.horizontal, -Theme.rowInset)
                        .overlay(alignment: .bottom) { Theme.hairline.frame(height: 1) }
                }
            }
            .accessibilityLabel(Ja.Talk.list)
        }
    }
}

/// How many replies are new in a conversation, as the node counts them: a chat icon with a dot and the number, `99+` above 99. Its words are the row's, so it is hidden from a screen reader.
struct UnreadMark: View {
    let count: Int

    var body: some View {
        HStack(spacing: 4) {
            Icon(.chat, size: 16).overlay(alignment: .bottomTrailing) { Circle().fill(Color.primary).frame(width: 6, height: 6).offset(x: 2, y: 2) }
            Text(count > TalkRowWords.mostShownUnread ? "\(JaFormat.integer(TalkRowWords.mostShownUnread))+" : JaFormat.integer(count)).font(.subheadline.monospacedDigit())
        }
        .foregroundStyle(.secondary)
        .accessibilityHidden(true)
    }
}

/// One agent of the list: its face with the ring of what the team's runtime says it is doing, its name, team and state in words, that a reply is awaited, and when its
/// conversation last moved. A flat row: a rule under it, nothing around it. A screen reader says all of it, as the ring and the dimming of a face are not the only way to know a state.
struct TalkRow: View {
    let agent: TalkableAgent
    let words: TalkRowWords
    /// The conversation beside the list is this one: a rule at the row's left and a light fill, and a screen reader hears it is selected.
    var isOpen = false

    var body: some View {
        HStack(alignment: .center, spacing: Theme.spacing) {
            Face(label: agent.label, kind: .agent, presence: words.presence)
            VStack(alignment: .leading, spacing: 3) {
                HStack(alignment: .firstTextBaseline, spacing: 6) {
                    ExpandableTitle(text: words.name)
                    if words.isAwaitingReply { Tag(text: Ja.Talk.awaitingReply, color: Color.accentColor) }
                }
                HStack(alignment: .firstTextBaseline, spacing: 8) {
                    Text(words.team).wrapping()
                    if let state = words.state { Text(state) }
                }
                .font(.footnote)
                .foregroundStyle(.secondary)
                if let hit = words.hit { Text(hit).font(.footnote).lineLimit(2).wrapping() }
                Text(words.last).font(.caption).foregroundStyle(.secondary)
            }
            Spacer(minLength: 0)
            if let unread = words.unread { UnreadMark(count: unread) }
            Image(systemName: "chevron.right").font(.caption.weight(.bold)).foregroundStyle(.secondary).accessibilityHidden(true)
        }
        .padding(.vertical, 10)
        .padding(.horizontal, Theme.rowInset)
        .background(isOpen ? Theme.selectedFill : Color.clear)
        .overlay(alignment: .leading) { if isOpen { Color.accentColor.frame(width: Theme.ruleWidth) } }
        .contentShape(Rectangle())
        .accessibilityElement(children: .ignore)
        .accessibilityLabel(words.spoken)
        .accessibilityHint(Ja.Talk.open(words.name))
        .accessibilityAddTraits(isOpen ? [.isButton, .isSelected] : .isButton)
    }
}
#endif
