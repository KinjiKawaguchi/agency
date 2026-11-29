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

/// "Talk to": the button on an agent's card, drawn only for an agent the node says may be written to (no entry in the list, no button, and never a
/// disabled one that implies it will work).
struct TalkToButton: View {
    let agentLabel: String
    let action: () -> Void

    var body: some View {
        Button(action: action) {
            Label(Ja.Talk.talkTo, systemImage: "bubble.left")
        }
        .font(.subheadline.weight(.semibold))
        .accessibilityLabel(Ja.Talk.talkToAgent(agentLabel))
    }
}
#endif
