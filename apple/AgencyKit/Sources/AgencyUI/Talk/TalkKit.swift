#if canImport(SwiftUI)
import AgencyAPI
import AgencyModel
import SwiftUI

/// What the screens of the talk with agents need from the app: the list the node gave, the kept messages, whether this phone has a key to sign them with
/// and how a conversation is made.
public struct TalkKit {
    public let store: TalkStore
    public let outbox: MessageOutbox
    /// Whether this phone can sign: without a key a conversation only reads.
    public let hasKey: Bool
    /// Makes the store of one conversation, for the agent the list holds.
    public let conversation: @MainActor (TalkableAgent) -> ConversationStore

    public init(store: TalkStore, outbox: MessageOutbox, hasKey: Bool, conversation: @escaping @MainActor (TalkableAgent) -> ConversationStore) {
        self.store = store
        self.outbox = outbox
        self.hasKey = hasKey
        self.conversation = conversation
    }

    /// What a card needs to offer "Talk to": the agents that have a conversation, and what opening one does.
    @MainActor func entry(open: @escaping (TalkTarget) -> Void) -> TalkEntry { TalkEntry(agents: store.agents, open: open) }
}

/// How the cards of the org chart and of the participants reach a conversation: only an agent the list holds is offered one.
struct TalkEntry {
    let agents: [TalkableAgent]
    let open: (TalkTarget) -> Void

    /// The conversation of an org's agent (`orgAgent` of the list), for the card of the chart of people.
    func target(orgAgent id: String, in org: String) -> TalkTarget? {
        agents.first { $0.org == org && $0.orgAgent == id }.map(TalkTarget.init)
    }

    /// The conversation of a participant of a team (its `talkWith`), for the participants' card.
    func target(org: String, team: String, talkWith: String?) -> TalkTarget? {
        guard let talkWith else { return nil }
        return agents.first { $0.org == org && $0.team == team && $0.talkWith == talkWith }.map(TalkTarget.init)
    }
}
#endif
