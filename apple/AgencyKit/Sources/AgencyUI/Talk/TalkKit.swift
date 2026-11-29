#if canImport(SwiftUI)
import AgencyAPI
import AgencyModel
import AgencyProtocol
import SwiftUI

/// What the screens of the talk with agents need from the app: the list the node gave, the kept messages, where the key this phone signs them with is kept
/// (none: no key) and how a conversation is made.
public struct TalkKit {
    public let store: TalkStore
    public let outbox: MessageOutbox
    /// Where this phone's key is kept, as the signer says it; `nil` without a key, and a conversation then only reads.
    public let deviceCustody: Custody?
    /// Makes the store of one conversation, for the agent the list holds.
    public let conversation: @MainActor (TalkableAgent) -> ConversationStore

    public init(store: TalkStore, outbox: MessageOutbox, deviceCustody: DeviceKeyCustody?, conversation: @escaping @MainActor (TalkableAgent) -> ConversationStore) {
        self.store = store
        self.outbox = outbox
        self.deviceCustody = deviceCustody?.word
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
