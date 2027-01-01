import Foundation

/// The drawings of the owner's icon set (agency#1538), icons and state marks, each a symbol of `design/icons/icons.svg` (ids `i-<name>` and `state-<name>`).
/// The same drawings are the web's and Android's; here they are drawn from the same data, never from SF Symbols.
public enum IconName: String, CaseIterable, Sendable {
    case search, filter, sort, add, close, back, undo, open, more, send, mic, chat, inbox, org, settings
    case oneByOne = "one-by-one"
    case orgChart = "org-chart"
    case edit, remove, refresh, copy, link, bell, check, lock, person, agent, clock, plug
    case key
    case keyRevoked = "key-revoked"
    case dock, float, minimize, up
    case display, devices, home, people, history, shield, info, leave, code, latency, quota, browser
    case personAdd = "person-add"
    case personCheck = "person-check"
    case joined, mail
    case notJoined = "not-joined"
    case outside
    case reply, sign
    case standIn = "stand-in"
    case handled, newest
    case head
    case activity, tasks, target, budget, results, timeline
    case whole, unwhole, point
    case subscription, permissions, view
    case seal, comment, resend, discard

    /// The id of the symbol in the sheet.
    public var symbolID: String { "i-" + rawValue }

    /// Drawn in the sheet and not adopted: a decision, a signature and the like stay word buttons (交わし: 決める, コメントする, 再送信, 破棄, 署名して送る).
    public var isAdopted: Bool {
        switch self {
        case .seal, .comment, .resend, .discard: false
        default: true
        }
    }

    /// The icons a screen may use.
    public static var adopted: [IconName] { allCases.filter(\.isAdopted) }
}

/// What a person or an agent is doing, as a mark (never colour alone): working a filled dot, idle a ring, not running a dashed ring.
public enum StateMarkName: String, CaseIterable, Sendable {
    case working, idle, away

    /// The id of the symbol in the sheet.
    public var symbolID: String { "state-" + rawValue }
}
