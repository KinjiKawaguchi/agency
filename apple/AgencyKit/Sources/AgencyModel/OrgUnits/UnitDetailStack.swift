import Foundation

/// Where the タスク tab of a unit draws the task and the project that are open. On a phone the unit's page is a screen pushed over the tree, and a task or a project is one more screen
/// pushed over the page: the navigation bar's back and the edge swipe take one step back, to the list, or from a task opened in a project to that project. Beside the tree the page has
/// no stack of its own, and the detail takes the tab's place under the unit's name and tabs, with a way back of its own.
public struct UnitDetailStack: Equatable, Sendable {
    public enum Placement: Equatable, Sendable {
        /// In the tab's place, under the unit's head and tabs.
        case inTab
        /// As a screen of its own on the navigation stack.
        case pushed
    }

    public let placement: Placement
    /// The key of the project that is open.
    public let project: String?
    /// The key of the task that is open.
    public let task: String?

    /// - Parameter isStacked: whether the unit's page is itself a screen pushed on a navigation stack (the tree alone on a phone).
    public init(isStacked: Bool, project: String?, task: String?) {
        placement = isStacked ? .pushed : .inTab
        self.project = project
        self.task = task
    }

    private var isPushed: Bool { placement == .pushed }

    /// Whether the project's screen is pushed over the list.
    public var pushesProject: Bool { isPushed && project != nil }

    /// Whether the task's screen is pushed over the list: a task opened from a row of the list or a card of the board.
    public var pushesTaskOverList: Bool { isPushed && project == nil && task != nil }

    /// Whether the task's screen is pushed over the project's screen: a task opened from the project's tasks, so that one step back is the project.
    public var pushesTaskOverProject: Bool { isPushed && project != nil && task != nil }

    /// Whether a detail draws its own way back: only in the tab's place. A pushed screen has the bar's back and the swipe, and a second way back would be one more that could go elsewhere.
    public var hasWayBackInPage: Bool { !isPushed }
}
