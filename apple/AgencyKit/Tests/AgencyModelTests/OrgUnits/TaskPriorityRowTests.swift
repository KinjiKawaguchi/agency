@testable import AgencyAPI
@testable import AgencyModel
import Foundation
import Testing

@Suite("What the priority row of a task says besides its value")
struct TaskPriorityRowTests {
    private func task(own: TicketPriority? = nil, effective: TicketPriority? = nil, inProject: Bool = false) -> UnitTask {
        UnitTask(
            key: "app/T-1", team: "app",
            ticket: Ticket(ref: "T-1", title: "A task", status: .next, priority: own, effectivePriority: effective, prioritizeWith: "target"),
            project: inProject ? ProjectRef(key: "app/E-1", title: "A project") : nil
        )
    }

    @Test("a task with a priority of its own can clear it, and a task in a project is told that it then follows the project")
    func clearOffered() {
        #expect(TaskPriorityRow.clearEntry(of: task(own: .low, effective: .low)) == Ja.UnitTasks.Detail.clear)
        #expect(TaskPriorityRow.clearEntry(of: task(own: .low, effective: .low, inProject: true)) == Ja.UnitTasks.Detail.clearToProject)
    }

    @Test("a task with no priority of its own has nothing to clear, whether it follows its project's or has none")
    func clearNotOffered() {
        #expect(TaskPriorityRow.clearEntry(of: task(effective: .high, inProject: true)) == nil)
        #expect(TaskPriorityRow.clearEntry(of: task()) == nil)
    }

    @Test("work that is deferred, its own or its project's, or has no priority, is not handed out")
    func notHandedOut() {
        #expect(TaskPriorityRow.isNotHandedOut(task(own: .deferred, effective: .deferred).ticket))
        #expect(TaskPriorityRow.isNotHandedOut(task(effective: .deferred, inProject: true).ticket))
        #expect(TaskPriorityRow.isNotHandedOut(task().ticket))
    }

    @Test("work that has a priority is handed out, and a priority this app does not know says nothing")
    func handedOut() {
        for given in [TicketPriority.highest, .high, .medium, .low, .unknown] {
            #expect(!TaskPriorityRow.isNotHandedOut(task(own: given, effective: given).ticket), "\(given)")
        }
    }
}
