import AgencyAPI
import Foundation

/// One line of the permissions on the page of a member, as the page says it: what it is about and what it is for them.
public struct MemberPermission: Equatable, Sendable, Identifiable {
    public enum Item: Equatable, Sendable {
        case decides, signs, reads, orgChanges
    }

    public let item: Item
    public let label: String
    public let value: String

    public var id: String { label }

    /// The line as the page draws it.
    public var words: String { Ja.UnitPerson.Permissions.line(label, value) }
}

/// What the page says a member may do (`web/src/pages/org-chart/ui/person/permissions.ts`, `PersonPage.tsx`). An agent decides nothing, signs nothing (it holds no key) and reads its own team. A person
/// decides the requests addressed to them; their role and what they read are not drawn until the node says the role, and the org changes of the root key are the viewer's own, on the node
/// that holds it. A member of a kind this app does not know has none said: it claims to be neither.
public enum MemberPermissions {
    /// - Parameters:
    ///   - isViewer: the page is the viewer's own.
    ///   - isRootNode: the org's root key is on the node that answers; `false` where that is not known, which claims nothing.
    public static func of(_ member: ChartMember, isViewer: Bool, isRootNode: Bool) -> [MemberPermission] {
        typealias W = Ja.UnitPerson.Permissions
        if member.kind == .unknown { return [] }
        if member.kind == .agent {
            return [
                MemberPermission(item: .decides, label: W.decides, value: W.none),
                MemberPermission(item: .signs, label: W.signs, value: W.holdsNoKey),
                MemberPermission(item: .reads, label: W.reads, value: W.ownTeam),
            ]
        }
        let decides = MemberPermission(item: .decides, label: W.decides, value: W.addressedToThem)
        return isViewer && isRootNode ? [decides, MemberPermission(item: .orgChanges, label: W.orgChanges, value: W.rootKeyHere)] : [decides]
    }
}
