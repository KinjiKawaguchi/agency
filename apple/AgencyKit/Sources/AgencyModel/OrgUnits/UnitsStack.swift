import Foundation

/// What the org screen draws of the tree, a member's page and a unit's page. On a phone they are one stack: the tree, then the member's page, then the unit (or the task of its team)
/// that was opened from the member's page, pushed over it, so that each step back uncovers the page it came from. A unit chosen in the tree has no member under it. Beside the tree
/// there is no stack: the member's page and the unit's page each take the place beside the tree, and a unit chosen, or a task the member's page was left for, takes the member's place.
public struct UnitsStack: Equatable, Sendable {
    public let isSplit: Bool
    public let hasMember: Bool
    public let hasUnit: Bool
    /// A task, or the narrowing of a team's tasks, that a member's page was left for.
    public let isLeftForTasks: Bool

    public init(isSplit: Bool, hasMember: Bool, hasUnit: Bool, isLeftForTasks: Bool) {
        self.isSplit = isSplit
        self.hasMember = hasMember
        self.hasUnit = hasUnit
        self.isLeftForTasks = isLeftForTasks
    }

    /// Whether the member's page is drawn at all: on a phone for as long as it is open, even under a unit page; beside the tree only while nothing takes its place.
    public var showsMember: Bool { hasMember && (!isSplit || (!isLeftForTasks && !hasUnit)) }

    /// The unit the tree marks: the one chosen, and on a phone, once its page was left by going back, the one just left, so that the owner finds their place in a deep tree. Beside the tree
    /// the page stands next to it, and a unit that is not chosen is not marked.
    public static func marked(chosen: String?, lastLeft: String?, isSplit: Bool) -> String? {
        chosen ?? (isSplit ? nil : lastLeft)
    }

    /// Whether the member's page is a screen pushed over the tree.
    public var pushesMember: Bool { !isSplit && showsMember }

    /// Whether the unit's page is pushed over the member's page: a unit, or a task, opened from the member.
    public var pushesUnitOverMember: Bool { !isSplit && showsMember && hasUnit }

    /// Whether the unit's page is pushed over the tree: a unit chosen in the tree.
    public var pushesUnitOverTree: Bool { !isSplit && !showsMember && hasUnit }
}
