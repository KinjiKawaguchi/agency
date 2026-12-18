import AgencyKit
import Foundation

/// What the system shows of a push that arrives while the app is in front. The app has its own banner for a few kinds of event (`NewsStore`); for those the system's banner is
/// left out, so that one event is one banner, and the list and the badge are kept. A push of any other kind, or of a kind whose own banner is off or not shown on this screen, is
/// shown by the system as it was.
public enum PushInFront {
    /// The kind of news banner that says the same event as the push does, when there is one.
    public static func newsKind(of userInfo: [AnyHashable: Any]) -> EventKind? {
        guard let link = NotificationLink(userInfo: userInfo) else { return nil }
        switch link {
        case .request: return .request
        case .devices: return .device
        case .decision: return .decision
        case .recovery, .root, .teamNode, .unit, .rule, .reply, .replies, .inbox: return nil
        }
    }

    /// Whether the system shows its banner for the push: unless the app's own banner of the same kind is the one that shows it.
    public static func showsSystemBanner(kind: EventKind?, newsKinds: Set<EventKind>) -> Bool {
        guard let kind else { return true }
        return !newsKinds.contains(kind)
    }
}
