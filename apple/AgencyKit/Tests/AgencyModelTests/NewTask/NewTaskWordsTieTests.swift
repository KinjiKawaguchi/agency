@testable import AgencyModel
import Foundation
import Testing

/// What asking for a new task says is the web's, letter for letter, read from the web's files. The web's `provisionalRef` (the name of a row the web shows before the node has made the
/// task) is not built: the app shows no row for a task the node has not made.
@Suite("The new task's words are the web's")
struct NewTaskWordsTieTests {
    private typealias Pair = (key: String, args: [String], app: String)
    private typealias W = Ja.NewTask

    @Test("the sheet's words are those of `newTask` in the tasks tab's file")
    func sheet() throws {
        let pairs: [Pair] = [
            ("newTask.open", [], W.open), ("newTask.title", [], W.title), ("newTask.count", ["12", "200"], W.count("12", "200")),
            ("newTask.tooLong", ["200"], W.tooLong("200")), ("newTask.hidden", [], W.hidden), ("newTask.team", [], W.team),
            ("newTask.project", [], W.project), ("newTask.noProject", [], W.noProject), ("newTask.priority", [], W.priority),
            ("newTask.noPriority", [], W.noPriority), ("newTask.create", [], W.create), ("newTask.cancel", [], W.cancel),
        ]
        let differences = try WebWords.named("unitTasks").mismatches(pairs)
        #expect(differences.isEmpty, Comment(rawValue: differences.joined(separator: "\n")))
    }

    @Test("the group of the head's actions is named as the web names it")
    func group() throws {
        let differences = try WebWords.named("orgUnits").mismatches([("page.actionsLabel", ["App"], W.actionsLabel("App"))])
        #expect(differences.isEmpty, Comment(rawValue: differences.joined(separator: "\n")))
    }

    @Test("the tray's and the log's words for a new task, and a node's refusal of one, are the web's")
    func desk() throws {
        let pairs: [Pair] = [
            ("recent.newTicket", [], W.asked(priority: nil)), ("recent.newTicketWith", ["高"], W.asked(priority: "高")),
            ("tray.ticketRefusals.harness", [], try #require(W.refusal(status: 404))), ("tray.ticketRefusals.owner", [], try #require(W.refusal(status: 403))),
        ]
        let differences = try WebWords.named("desk").mismatches(pairs)
        #expect(differences.isEmpty, Comment(rawValue: differences.joined(separator: "\n")))
    }
}
