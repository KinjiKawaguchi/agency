@testable import AgencyAPI
@testable import AgencyModel
import Foundation
import Testing

/// A project whose tasks are all done (n of n) is never in the projects list, whatever n is and however the list is asked for.
@Suite("The projects list leaves out a finished project")
struct ListedProjectsTests {
    private func ticket(_ ref: String, _ status: String) -> String {
        #"{"ref":"\#(ref)","title":"\#(ref.lowercased())","status":"\#(status)","pullRequests":[]}"#
    }

    private func epic(_ ref: String, _ statuses: [String]) -> String {
        let children = statuses.enumerated().map { ticket("\(ref)-\($0.offset)", $0.element) }
        return String(ticket(ref, "inProgress").dropLast()) + #","children":[\#(children.joined(separator: ","))]}"#
    }

    private func projects(_ epics: [(String, [String])]) -> [UnitProject] {
        let json = #"{"org":"acme","team":"app","generatedAt":"2026-12-02T12:00:00Z","epics":[\#(epics.map { epic($0.0, $0.1) }.joined(separator: ","))],"withoutEpic":[]}"#
        let team = try! JSONDecoder().decode(TeamTickets.self, from: Data(json.utf8))
        return UnitTaskItems.items(of: [team]).projects
    }

    @Test("a project with every task done is not listed, whatever the number")
    func finishedIsNotListed() {
        for n in [1, 2, 3, 14, 200] {
            #expect(projects([("P", Array(repeating: "done", count: n))])[0].isListed == false, "\(n) of \(n)")
        }
    }

    @Test("a project with any task not done is listed")
    func openIsListed() {
        for statuses in [["done", "done", "next"], ["backlog"], ["done", "unknown"], ["inProgress", "done"], ["release", "done"]] {
            #expect(projects([("P", statuses)])[0].isListed, "\(statuses)")
        }
    }

    @Test("a project with no task is listed: it is not finished with nothing")
    func emptyIsListed() {
        #expect(projects([("P", [])])[0].isListed)
    }

    @Test("the list keeps the order of the projects and leaves out the finished ones")
    func listKeepsOrder() {
        let all = projects([("A", ["done", "done"]), ("B", ["next", "done"]), ("C", []), ("D", ["done"]), ("E", ["backlog"])])
        #expect(UnitTaskList.listed(all).map(\.epic.ticket.rawRef) == ["B", "C", "E"])
    }

    @Test("every way of narrowing the list goes through the rule")
    func narrowingGoesThroughTheRule() {
        let all = projects([("A", ["done"]), ("B", ["next"])])
        for filters in [TaskFilters(), TaskFilters(project: .only("app/A")), TaskFilters(priority: .all), TaskFilters(assignee: .all)] {
            #expect(UnitTaskList.projects(all, matching: filters).contains { $0.epic.ticket.rawRef == "A" } == false)
        }
        #expect(UnitTaskList.projects(all, matching: TaskFilters()).map(\.epic.ticket.rawRef) == ["B"])
    }

    @Test("the board keeps the finished project for its tasks, and the list has none of it")
    func boardKeepsTasks() {
        let all = projects([("A", ["done", "done"]), ("B", ["next"])])
        #expect(all.map(\.epic.ticket.rawRef) == ["A", "B"])
        #expect(UnitTaskList.listed(all).map(\.epic.ticket.rawRef) == ["B"])
    }

    @Test("the switch counts the tasks not done and the projects of the list, and the assignees come from the list")
    func countsAndAssigneesComeFromTheList() {
        let all = projects([("A", ["done", "done"]), ("B", ["next", "done"]), ("C", [])])
        let counts = UnitTaskList.counts(tasks: [], projects: all)
        #expect(counts.projects == 2)
        #expect(counts.tasks == 0)
        #expect(UnitTaskList.projectTickets(all).map(\.rawRef) == ["B", "C"])
    }
}
