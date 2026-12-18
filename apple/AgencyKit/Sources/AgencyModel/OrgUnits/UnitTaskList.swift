import AgencyAPI
import Foundation

/// One narrowing of the list: no narrowing, the tasks that have none of the thing, or one value of it. A value is never a word that stands for "all" or "none".
public enum Narrowing<Value: Hashable & Sendable>: Hashable, Sendable {
    case all
    case none
    case only(Value)
}

/// What the viewer has narrowed the tab to: a priority (`.none` is a task with no priority, or one this app does not know), an assignee, a project.
public struct TaskFilters: Equatable, Sendable {
    public var priority: Narrowing<TicketPriority> = .all
    public var assignee: Narrowing<String> = .all
    /// The key of a project (`UnitProject.key`); `.none` is a task in no project.
    public var project: Narrowing<String> = .all

    public init(priority: Narrowing<TicketPriority> = .all, assignee: Narrowing<String> = .all, project: Narrowing<String> = .all) {
        self.priority = priority
        self.assignee = assignee
        self.project = project
    }

    public static let none = TaskFilters()
    public var isNarrowing: Bool { self != .none }

    /// The narrowings the menus still offer: a person or a project that has left the answer at a refresh, or "no project" on the projects' list, is dropped, so that no narrowing
    /// stays on that no menu shows and the list is not empty for a reason nobody can see.
    public func offered(assignees: [String], projects: [String], showsNoProject: Bool) -> TaskFilters {
        var kept = self
        if case .only(let name) = assignee, !assignees.contains(name) { kept.assignee = .all }
        switch project {
        case .only(let key) where !projects.contains(key): kept.project = .all
        case .none where !showsNoProject: kept.project = .all
        case .all, .none, .only: break
        }
        return kept
    }
}

/// The tasks of one state, highest priority first.
public struct StateGroup: Equatable, Sendable, Identifiable {
    public let state: TicketStatus
    public let tasks: [UnitTask]
    public var id: TicketStatus { state }
}

/// How the tab cuts the tasks and the projects: filters, groups by state, the order inside them.
public enum UnitTaskList {
    /// The priorities a filter offers, in the order they are offered: all, the five, and none.
    public static let priorityChoices: [Narrowing<TicketPriority>] = [.all, .only(.highest), .only(.high), .only(.medium), .only(.low), .only(.deferred), .none]

    private static func matches(_ priority: TicketPriority?, _ filter: Narrowing<TicketPriority>) -> Bool {
        switch filter {
        case .all: true
        case .none: priority == nil || priority == .unknown
        case .only(let wanted): priority == wanted
        }
    }

    private static func matches(_ assignee: String?, _ filter: Narrowing<String>) -> Bool {
        switch filter {
        case .all: true
        case .none: assignee == nil
        case .only(let wanted): assignee == wanted
        }
    }

    /// The names of the people the tasks are held by, in the order they first appear.
    public static func assignees(of tickets: [Ticket]) -> [String] {
        var names: [String] = []
        for case let name? in tickets.map(\.assignee) where !names.contains(name) { names.append(name) }
        return names
    }

    public static func tasks(_ tasks: [UnitTask], matching filters: TaskFilters) -> [UnitTask] {
        tasks.filter { task in
            guard matches(task.ticket.effectivePriority, filters.priority), matches(task.ticket.assignee, filters.assignee) else { return false }
            switch filters.project {
            case .all: return true
            case .none: return task.project == nil
            case .only(let key): return task.project?.key == key
            }
        }
    }

    /// The projects of the board that the projects list shows: the ones that are not finished (`UnitProject.isListed`).
    public static func listed(_ projects: [UnitProject]) -> [UnitProject] { projects.filter(\.isListed) }

    /// The counts on the switch between tasks and projects: the tasks not done, and the projects of the list.
    public static func counts(tasks: [UnitTask], projects: [UnitProject]) -> (tasks: Int, projects: Int) {
        (UnitTaskItems.openCount(tasks), listed(projects).count)
    }

    /// The tickets of the projects of the list, which the assignees offered for the projects are taken from.
    public static func projectTickets(_ projects: [UnitProject]) -> [Ticket] { listed(projects).map(\.epic.ticket) }

    /// A project is kept by the priority and the assignee, and by the project filter when it names this one: a task in no project is no project. A finished project is never kept.
    public static func projects(_ projects: [UnitProject], matching filters: TaskFilters) -> [UnitProject] {
        listed(projects).filter { project in
            guard matches(project.epic.ticket.effectivePriority, filters.priority), matches(project.epic.ticket.assignee, filters.assignee) else { return false }
            switch filters.project {
            case .all: return true
            case .none: return false
            case .only(let key): return key == project.key
            }
        }
    }

    /// Highest priority first, and the order the nodes gave inside one priority.
    private static func byPriority<Item>(_ items: [Item], _ priority: (Item) -> TicketPriority?) -> [Item] {
        items.enumerated()
            .sorted { (UnitTaskItems.level(of: priority($1.element)), $0.offset) < (UnitTaskItems.level(of: priority($0.element)), $1.offset) }
            .map(\.element)
    }

    /// The tasks in a group for each state that has one, in `UnitTaskItems.stateOrder`, each group with its highest priority first.
    public static func groups(of tasks: [UnitTask]) -> [StateGroup] {
        UnitTaskItems.stateOrder.compactMap { state in
            let held = tasks.filter { $0.ticket.status == state }
            return held.isEmpty ? nil : StateGroup(state: state, tasks: byPriority(held) { $0.ticket.effectivePriority })
        }
    }

    /// The states the board has a column for, from what is being worked on to what waits; the finished ones are added when asked for.
    public static let boardStates: [TicketStatus] = [.inProgress, .release, .next, .backlog]

    /// How many items one column of the board shows; the rest are counted.
    public static let boardMost = 40

    /// The columns of the board: one for each of `boardStates` (an empty one is still a column), the finished ones after them when `showDone`, and a column for a state this app does
    /// not know only when a task is in it, so that no task is left off the board. Each column has its highest priority first.
    public static func columns(of tasks: [UnitTask], showDone: Bool) -> [StateGroup] {
        var states = boardStates + (showDone ? [.done] : [])
        if tasks.contains(where: { $0.ticket.status == .unknown }) { states.append(.unknown) }
        return states.map { state in
            StateGroup(state: state, tasks: byPriority(tasks.filter { $0.ticket.status == state }) { $0.ticket.effectivePriority })
        }
    }

    /// The projects by state, then by priority, highest first, and the order the nodes gave inside one of both.
    public static func rows(of projects: [UnitProject]) -> [UnitProject] {
        func rank(_ project: UnitProject) -> Int { UnitTaskItems.stateOrder.firstIndex(of: project.epic.ticket.status) ?? UnitTaskItems.stateOrder.count }
        return projects.enumerated()
            .sorted { first, second in
                let (a, b) = (first.element, second.element)
                if rank(a) != rank(b) { return rank(a) < rank(b) }
                let (levelA, levelB) = (UnitTaskItems.level(of: a.epic.ticket.effectivePriority), UnitTaskItems.level(of: b.epic.ticket.effectivePriority))
                return levelA != levelB ? levelA > levelB : first.offset < second.offset
            }
            .map(\.element)
    }
}
