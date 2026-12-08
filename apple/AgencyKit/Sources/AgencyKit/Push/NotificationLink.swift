import Foundation

/// Where a tapped notification leads, from the `agency` keys of its payload.
///
/// A request's payload has no `type` (`{ "agency": { "org", "team", "request" } }`); the others name it:
/// `{ "agency": { "type": "device" } }`, `{ "agency": { "type": "decision", "org", "team", "id" } }` and
/// `{ "agency": { "type": "recovery", "org" } }`, `{ "agency": { "type": "root", "org", "id" } }` and
/// `{ "agency": { "type": "teamNode", "org", "team", "teams", "state" } }`, a version an agent's unit key signed,
/// `{ "agency": { "type": "unit", "org", "unit", "agent", "isRemoval" } }`, a rule that is broken, `{ "agency": { "type": "rule", "org", "unit", "plugin", "node" } }`,
/// and a reply of an AI agent,
/// `{ "agency": { "type": "reply", "org", "team", "talkWith" } }`: it names a conversation by plain identifiers and never carries the reply's
/// text, which the conversation reads from the node.
public enum NotificationLink: Equatable, Sendable {
    case request(RequestLink)
    /// A device asks to be added: the devices screen.
    case devices
    /// A decision was refused: the desk, where its team's requests are.
    case decision(org: String, team: String, id: String)
    /// A recovery of an org was started: the desk, where it is said at the top.
    case recovery(org: String)
    /// A change someone asked the root key to sign is held for the owner: the desk, where the item for what waits is.
    case root(org: String)
    /// A team's node has not answered the owner's node for 24 hours, or answers again: the desk, as the web's notice leads (the chart says
    /// since when a team's node does not answer).
    case teamNode(org: String)
    /// An agent's unit key signed a version of an org the owner is the root of: the desk, as the web's notice leads. What changed is in the notice's own words, and the
    /// unit and the agent it names are for the history, which the owner reads with `agency audit`.
    case unit(org: String)
    /// A rule of a unit's plugin is broken: the unit's page, which reads what is broken and by how much from the node. Only the org and the unit are read from the
    /// payload; the node's own words for the alert carry nothing else.
    case rule(org: String, unit: String)
    /// An AI agent replied: the conversation with it, by the org, the team and the route key of the agent (`talkWith`).
    case reply(org: String, team: String, talkWith: String)
    /// A reply whose conversation the payload does not name by identifiers this app takes: the list of conversations.
    case replies
    /// A push this app cannot place (a payload that is not its own, a type it does not know, an identifier that is odd): the inbox, where what waits is.
    /// It is only ever made by `NotificationTap.opening(userInfo:)`; no payload names it.
    case inbox

    /// The org the notification is about, when it names one.
    public var org: String? {
        switch self {
        case .request(let link): link.org
        case .decision(let org, _, _): org
        case .recovery(let org): org
        case .root(let org): org
        case .teamNode(let org): org
        case .unit(let org): org
        case .rule(let org, _): org
        case .reply(let org, _, _): org
        case .devices, .replies, .inbox: nil
        }
    }

    /// Returns `nil` for a payload that is not ours, a type this app does not know, or an identifier that
    /// is missing or odd, so that nothing in a payload can change which screen is opened.
    public init?(userInfo: [AnyHashable: Any]) {
        guard let keys = userInfo["agency"] as? [String: Any] else { return nil }
        switch keys["type"] {
        case nil:
            guard let link = RequestLink(userInfo: userInfo) else { return nil }
            self = .request(link)
        case let type as String where type == "device":
            self = .devices
        case let type as String where type == "decision":
            guard let org = RequestLink.identifier(keys["org"]), let team = RequestLink.identifier(keys["team"]),
                  let id = RequestLink.identifier(keys["id"])
            else { return nil }
            self = .decision(org: org, team: team, id: id)
        case let type as String where type == "recovery":
            guard let org = RequestLink.identifier(keys["org"]) else { return nil }
            self = .recovery(org: org)
        case let type as String where type == "root":
            // The held change's handle (`id`) is the node's; the desk shows what waits, so only the org is kept.
            guard let org = RequestLink.identifier(keys["org"]) else { return nil }
            self = .root(org: org)
        case let type as String where type == "teamNode":
            // The team and how many wait on the node are for the words of the notice, which the system makes from `loc-key`; where it leads
            // is the org's desk.
            guard let org = RequestLink.identifier(keys["org"]) else { return nil }
            self = .teamNode(org: org)
        case let type as String where type == "unit":
            // The unit, the agent and whether something was removed are for the notice's words, which the node writes; where it leads is the org's desk.
            guard let org = RequestLink.identifier(keys["org"]) else { return nil }
            self = .unit(org: org)
        case let type as String where type == "rule":
            // The page of the unit says what is broken; the plugin, the node and anything else the payload carries are not read.
            guard let org = RequestLink.identifier(keys["org"]), let unit = RequestLink.identifier(keys["unit"]) else { return nil }
            self = .rule(org: org, unit: unit)
        case let type as String where type == "reply":
            // A reply names its conversation by plain identifiers; a payload that names none of them, or an odd one, opens the list, which is
            // one screen whatever the payload says.
            guard let org = RequestLink.identifier(keys["org"]), let team = RequestLink.identifier(keys["team"]),
                  let talkWith = RequestLink.identifier(keys["talkWith"])
            else {
                self = .replies
                return
            }
            self = .reply(org: org, team: team, talkWith: talkWith)
        default:
            return nil
        }
    }
}
