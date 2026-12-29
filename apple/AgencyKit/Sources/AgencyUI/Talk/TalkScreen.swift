#if canImport(SwiftUI)
import AgencyModel
import SwiftUI

/// The talk entry (チャット): the agents the owner may talk to, newest conversation first, and a conversation. On a phone the conversation is pushed over the list; from `Theme.splitFrom`
/// the list stands at the left and the conversation beside it, the open one marked in the list, and a pane that says to choose one while none is open. A tapped reply names the
/// conversation to open (`openConversation`, the router's): the screen takes it once, and says it is gone only when the list of agents has been read and does not hold it.
public struct TalkScreen: View {
    private let talk: TalkKit
    private let onSignInAgain: () -> Void
    /// The conversation a tapped reply, or a "Talk to" on a card, names: the screen opens it and sets this back to `nil`.
    @Binding private var openConversation: ConversationRoute?
    /// The conversations opened over the list; beside it, only the last is open.
    @State private var conversations: [TalkTarget] = []

    public init(talk: TalkKit, openConversation: Binding<ConversationRoute?> = .constant(nil), onSignInAgain: @escaping () -> Void) {
        self.init(talk: talk, openConversation: openConversation, opened: [], onSignInAgain: onSignInAgain)
    }

    /// - Parameter opened: the conversations open when the screen first draws, for a rendering that has no tap to make.
    init(talk: TalkKit, openConversation: Binding<ConversationRoute?>, opened: [TalkTarget], onSignInAgain: @escaping () -> Void) {
        self.talk = talk
        _openConversation = openConversation
        _conversations = State(initialValue: opened)
        self.onSignInAgain = onSignInAgain
    }

    public var body: some View {
        // The width is the geometry of this layout pass, so that the first drawing has it.
        GeometryReader { geometry in
            if geometry.size.width >= Theme.splitFrom { beside } else { pushed }
        }
        .task { await talk.store.refresh() }
        .onChange(of: openConversation, initial: true) { _, route in
            guard let route else { return }
            conversations = [TalkTarget(org: route.org, team: route.team, talkWith: route.talkWith)]
            openConversation = nil
        }
    }

    private func list(open: TalkTarget?, onOpen: @escaping (TalkTarget) -> Void) -> some View {
        TalkPage(store: talk.store, openTarget: open, onOpen: onOpen, onSignInAgain: onSignInAgain)
    }

    private var pushed: some View {
        NavigationStack(path: $conversations) {
            list(open: nil) { conversations.append($0) }
                // The back button of a pushed conversation reads the menu's own name for the entry, as the web's 「‹ チャット」 does.
                .navigationTitle(Ja.Talk.menu)
                .navigationDestination(for: TalkTarget.self) { conversation(of: $0, onSeeAgents: { conversations = [] }) }
                #if os(iOS)
                .navigationBarTitleDisplayMode(.inline)
                #endif
        }
    }

    private var beside: some View {
        TalkSplit(list: list(open: conversations.last) { conversations = [$0] }, pane: pane)
    }

    /// The conversation open beside the list; a new one replaces it with its own state. While none is open the pane says to choose one, but only once the list has agents:
    /// while it is read, when it failed and when nobody can be talked to, a request to choose would point at nothing.
    @ViewBuilder
    private var pane: some View {
        if let target = conversations.last {
            conversation(of: target).id(target)
        } else if talk.store.hasRead && !talk.store.agents.isEmpty {
            TalkChoosePrompt()
        }
    }

    @ViewBuilder
    private func conversation(of target: TalkTarget, onSeeAgents: (() -> Void)? = nil) -> some View {
        if let agent = talk.store.agent(org: target.org, team: target.team, talkWith: target.talkWith) {
            ConversationHost(agent: agent, kit: talk, onSeeAgents: onSeeAgents, onSignInAgain: onSignInAgain)
        } else if !talk.store.hasRead {
            // Opened from a notification before the list of agents was read: the conversation is not gone, it is not read yet.
            SkeletonCard().padding(Theme.gutter)
        } else {
            Text(Ja.Talk.gone).font(.subheadline).foregroundStyle(.secondary).wrapping().padding(Theme.gutter)
        }
    }
}

/// The list at the left, a hairline, and the pane beside it.
struct TalkSplit<List: View, Pane: View>: View {
    /// The list's own width when a conversation stands beside it.
    static var listWidth: CGFloat { 340 }

    let list: List
    let pane: Pane

    var body: some View {
        HStack(alignment: .top, spacing: 0) {
            list.frame(width: Self.listWidth)
            Theme.hairline.frame(width: 1)
            pane.frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
        }
    }
}

/// What the pane says while no conversation is open.
struct TalkChoosePrompt: View {
    var body: some View {
        Text(Ja.Talk.choose).font(.subheadline).foregroundStyle(.secondary).wrapping().padding(Theme.gutter).frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
    }
}
#endif
