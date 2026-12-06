@testable import AgencyAPI
@testable import AgencyModel
import Foundation
import Testing

/// The タスク tab's words are the web's, letter for letter, read from `web/src/i18n/ja/unitTasks.ts`: a change on either side fails here, and a word the web adds fails here until it is
/// compared.
@Suite("The tasks tab's words are the web's")
struct UnitTasksWordsTieTests {
    private typealias Pair = (key: String, args: [String], app: String)

    private static func pairs() -> [Pair] { heads() + filters() + rows() + details() + notices() + states() }

    private static func heads() -> [Pair] {
        typealias W = Ja.UnitTasks
        let list: [Pair] = [
            ("what", [], W.what), ("loading", [], W.loading), ("switchLabel", [], W.switchLabel),
            ("tasks", ["12"], W.tasks("12")), ("projects", ["3"], W.projects("3")), ("priorityOf", ["高"], W.priorityOf("高")),
        ]
        return list
    }

    private static func filters() -> [Pair] {
        typealias W = Ja.UnitTasks.Filters
        let list: [Pair] = [
            ("filters.label", [], W.label), ("filters.priority", [], W.priority), ("filters.assignee", [], W.assignee), ("filters.project", [], W.project),
            ("filters.unassigned", [], W.unassigned), ("filters.noProject", [], W.noProject), ("filters.remove", [], W.remove),
        ]
        return list
    }

    private static func rows() -> [Pair] {
        typealias W = Ja.UnitTasks
        let list: [Pair] = [
            ("group.fold", ["作業中", "4"], W.Group.fold("作業中", "4")), ("group.more", ["20"], W.Group.more("20")),
            ("row.team", ["App"], W.Row.team("App")), ("row.pullRequest", ["41"], W.Row.pullRequest(41)), ("row.unassigned", [], W.Row.unassigned),
            ("list", ["作業中"], W.list("作業中")),
            ("view.label", [], W.Layout.label), ("view.list", [], W.Layout.list), ("view.board", [], W.Layout.board), ("showDone", [], W.showDone),
            ("board.label", [], W.Board.label), ("board.more", ["12"], W.Board.more("12")),
            ("projectHeads.project", [], W.ProjectHeads.project), ("projectHeads.owner", [], W.ProjectHeads.owner), ("projectHeads.done", [], W.ProjectHeads.done),
            ("progress", ["2", "5"], W.progress("2", "5")), ("progressOf", ["Forms"], W.progressOf("Forms")),
        ]
        return list
    }

    private static func details() -> [Pair] {
        typealias W = Ja.UnitTasks.Detail
        let list: [Pair] = [
            ("detail.back", [], W.back), ("detail.backTo", ["タスク"], W.backTo("タスク")), ("detail.textOnBoard", [], W.textOnBoard), ("detail.properties", [], W.properties),
            ("detail.state", [], W.state), ("detail.priority", [], W.priority), ("detail.assignee", [], W.assignee), ("detail.project", [], W.project), ("detail.none", [], W.none),
            ("detail.team", [], W.team), ("detail.points", [], W.points), ("detail.pullRequests", [], W.pullRequests), ("detail.openPullRequests", ["3"], W.openPullRequests("3")),
            ("detail.noPullRequests", [], W.noPullRequests), ("detail.cannotChange", [], W.cannotChange), ("detail.effectiveFromProject", ["高"], W.effectiveFromProject("高")),
        ]
        return list
    }

    private static func notices() -> [Pair] {
        typealias W = Ja.UnitTasks
        let list: [Pair] = [
            ("empty.title", [], W.Empty.title), ("empty.text", [], W.Empty.text), ("noTeam.title", [], W.NoTeam.title), ("noTeam.text", [], W.NoTeam.text),
            ("noMatch.text", [], W.NoMatch.text), ("noMatch.remove", [], W.NoMatch.remove),
            ("teamsMissing", [], W.teamsMissing), ("missing", ["App"], W.missing("App")), ("notNamed", ["App"], W.notNamed("App")),
        ]
        return list
    }

    private static func states() -> [Pair] {
        typealias W = Ja.UnitTasks
        let states: [(String, TicketStatus)] = [("backlog", .backlog), ("next", .next), ("inProgress", .inProgress), ("release", .release), ("done", .done), ("unknown", .unknown)]
        let priorities: [(String, TicketPriority?)] = [("highest", .highest), ("high", .high), ("medium", .medium), ("low", .low), ("deferred", .deferred), ("none", nil)]
        let stateWords: [Pair] = states.map { (key: "states.\($0.0)", args: [String](), app: W.state($0.1)) }
        let priorityWords: [Pair] = priorities.map { (key: "priorities.\($0.0)", args: [String](), app: W.priority($0.1)) }
        return stateWords + priorityWords
    }

    @Test("each word of the tab is the web's, read from the web's file")
    func same() throws {
        let web = try WebWords.named("unitTasks")
        for (key, args, app) in Self.pairs() {
            let word = try #require(web.text(key, args), "the web has no \(key)")
            #expect(app == word, "\(key): the app says \(app), the web says \(word)")
        }
    }

    /// The web's words of the board, the details, the new task and the choice of view: the app has none of those screens yet, and the slice that builds each compares its words here. The same goes for the words of the web's filter chips, which the app's menus do not draw.
    private static let notBuiltYet: Set<String> = [
        "board.label",
        "board.more",
        "detail.activity",
        "detail.activityCut",
        "detail.activityNotReported",
        "detail.activityUnavailable",
        "detail.aim",
        "detail.aimUnread",
        "detail.clear",
        "detail.clearToProject",
        "detail.event.itemAdded.else",
        "detail.event.itemAdded.if",
        "detail.event.prMerged.else",
        "detail.event.prMerged.if",
        "detail.event.prOpened.else",
        "detail.event.prOpened.if",
        "detail.event.statusChanged",
        "detail.lead",
        "detail.noActivity",
        "detail.noAim",
        "detail.noTargetOf",
        "detail.noTasks",
        "detail.notHandedOut",
        "detail.progress",
        "detail.progressEnd",
        "detail.readAgain",
        "detail.tally",
        "filters.applied",
        "filters.assigneeOf",
        "filters.clearAll",
        "filters.drop",
        "filters.projectOf",
        "filters.withCount",
        "newTask.cancel",
        "newTask.count",
        "newTask.create",
        "newTask.hidden",
        "newTask.noPriority",
        "newTask.noProject",
        "newTask.open",
        "newTask.priority",
        "newTask.project",
        "newTask.provisionalRef",
        "newTask.team",
        "newTask.title",
        "newTask.tooLong",
        "showDone",
        "view.board",
        "view.label",
        "view.list",
    ]

    @Test("every word of the web's tab is compared here or named as not built yet, so a new one is looked at when it is first written")
    func nothingUnseen() throws {
        let web = try WebWords.named("unitTasks")
        let seen = Set(Self.pairs().map(\.key)).union(Self.notBuiltYet)
        #expect(Set(web.entries.keys) == seen, "unseen: \(Set(web.entries.keys).subtracting(seen).sorted()), gone from the web: \(seen.subtracting(web.entries.keys).sorted())")
    }
}
