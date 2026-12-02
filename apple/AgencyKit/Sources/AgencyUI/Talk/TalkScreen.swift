#if canImport(SwiftUI)
import AgencyModel
import SwiftUI

/// The talk entry (会話): the agents the owner may talk to, newest conversation first, and a conversation opened over the list. A tapped reply names the conversation to open
/// (`openConversation`, the router's): the screen takes it once, and says it is gone only when the list of agents has been read and does not hold it.
public struct TalkScreen: View {
    private let talk: TalkKit
    private let onSignInAgain: () -> Void
    /// The conversation a tapped reply, or a "Talk to" on a card, names: the screen opens it and sets this back to `nil`.
    @Binding private var openConversation: ConversationRoute?
    /// The conversations opened over the list.
    @State private var conversations: [TalkTarget] = []

    public init(talk: TalkKit, openConversation: Binding<ConversationRoute?> = .constant(nil), onSignInAgain: @escaping () -> Void) {
        self.talk = talk
        _openConversation = openConversation
        self.onSignInAgain = onSignInAgain
    }

    public var body: some View {
        NavigationStack(path: $conversations) {
            TalkPage(store: talk.store, onOpen: { conversations.append($0) }, onSignInAgain: onSignInAgain)
                .task { await talk.store.refresh() }
                .onChange(of: openConversation, initial: true) { _, route in
                    guard let route else { return }
                    conversations = [TalkTarget(org: route.org, team: route.team, talkWith: route.talkWith)]
                    openConversation = nil
                }
                .navigationDestination(for: TalkTarget.self) { target in
                    if let agent = talk.store.agent(org: target.org, team: target.team, talkWith: target.talkWith) {
                        ConversationHost(agent: agent, kit: talk, onSignInAgain: onSignInAgain)
                    } else if talk.store.hasAnswered != true {
                        // Opened from a notification before the list of agents was read: the conversation is not gone, it is not read yet.
                        SkeletonCard().padding(Theme.gutter)
                    } else {
                        Text(Ja.Talk.gone).font(.subheadline).foregroundStyle(.secondary).wrapping().padding(Theme.gutter)
                    }
                }
                #if os(iOS)
                .navigationBarTitleDisplayMode(.inline)
                #endif
        }
    }
}
#endif
