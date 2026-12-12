#if canImport(SwiftUI)
import AgencyAPI
import AgencyModel
import SwiftUI

/// A conversation, named as the node names it: the team and the agent's `talkWith`. What a card's button and a row of the list hand to the screen
/// that opens the conversation, which finds the agent in the list the node gave.
public struct TalkTarget: Hashable, Sendable {
    public let org: String
    public let team: String
    public let talkWith: String

    public init(org: String, team: String, talkWith: String) {
        self.org = org
        self.team = team
        self.talkWith = talkWith
    }

    public init(_ agent: TalkableAgent) {
        self.init(org: agent.org, team: agent.team, talkWith: agent.talkWith)
    }
}

/// "Talk to": the button beside an agent, drawn only for an agent the node says may be written to (no entry in the list, no button, and never a
/// disabled one that implies it will work). It is the icon of talking alone, 44 points across; the word and the agent's name are what VoiceOver
/// reads and what the pointer shows.
struct TalkToButton: View {
    let agentLabel: String
    let action: () -> Void

    var body: some View {
        IconButton(name: .chat, word: Ja.Talk.talkToAgent(agentLabel), action: action)
    }
}
#endif
