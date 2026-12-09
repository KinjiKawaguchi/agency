@testable import AgencyAPI
@testable import AgencyModel
import Foundation
import Testing

@Suite("A project's detail")
struct UnitProjectDetailTests {
    private func ticket(_ ref: String, status: TicketStatus = .inProgress, title: String = "Sign in again", assignee: String? = nil, effective: TicketPriority? = nil) -> Ticket {
        Ticket(ref: ref, title: title, status: status, assignee: assignee, priority: nil, effectivePriority: effective, pullRequests: [])
    }

    private func project(_ ref: String = "app#1", children: [TicketStatus] = [.done, .inProgress, .backlog], title: String = "Epic: Forms", assignee: String? = nil, effective: TicketPriority? = nil) -> UnitProject {
        let kids = children.enumerated().map { ticket("app#\($0.offset + 10)", status: $0.element) }
        return UnitProject(key: UnitTaskItems.key(team: "app", ref: ref), team: "app", epic: TicketEpic(ticket: ticket(ref, title: title, assignee: assignee, effective: effective), children: kids))
    }

    private func task(_ ref: String, in project: UnitProject?) -> UnitTask {
        UnitTask(key: UnitTaskItems.key(team: "app", ref: ref), team: "app", ticket: ticket(ref), project: project.map { ProjectRef(key: $0.key, title: "Forms") })
    }

    @Test("the lines are the web's, in its order: state, priority, lead, team")
    func lines() {
        let detail = UnitProjectDetail(project: project(assignee: "lead", effective: .high), tasks: [], teamName: "App")
        #expect(detail.properties.map(\.label) == ["状態", "優先度", "責任者", "チーム"])
        #expect(detail.properties.map(\.words) == ["作業中", "高", "lead", "App"])
        #expect(detail.ref == "app#1" && detail.title == "Forms", "the title is the short one the list shows")
    }

    @Test("a project nobody leads and with no priority says so in the words of the list")
    func absences() {
        let detail = UnitProjectDetail(project: project(), tasks: [], teamName: "App")
        #expect(detail.properties[1].words == Ja.UnitTasks.priority(nil) && detail.properties[2].words == Ja.UnitTasks.Row.unassigned)
    }

    @Test("how far it is counts its children that are done out of all of them, and says what is left")
    func progress() {
        let detail = UnitProjectDetail(project: project(), tasks: [], teamName: "App")
        #expect(detail.done == 1 && detail.total == 3)
        #expect(detail.tally == "完了 1 件、残り 2 件")
        let none = UnitProjectDetail(project: project(children: []), tasks: [], teamName: "App")
        #expect(none.done == 0 && none.total == 0 && none.tally == "完了 0 件、残り 0 件")
    }

    @Test("its tasks are those whose project it is, in the order the nodes gave, and no others")
    func tasks() {
        let forms = project("app#1")
        let other = project("app#2")
        let mine = [task("app#10", in: forms), task("app#12", in: forms)]
        let all = [mine[0], task("app#11", in: other), task("app#13", in: nil), mine[1]]
        #expect(UnitProjectDetail(project: forms, tasks: all, teamName: "App").tasks == mine)
        #expect(UnitProjectDetail(project: other, tasks: [], teamName: "App").tasks.isEmpty)
    }

    @Test("its priority is decided like a task's own: a ticket in no project")
    func priorityTarget() {
        let forms = project("app#1")
        #expect(forms.priorityTarget.ticket == forms.epic.ticket && forms.priorityTarget.project == nil)
        #expect(forms.priorityTarget.key == forms.key && forms.priorityTarget.team == forms.team)
    }

    @Test("a project that the whole answer no longer has closes the detail; while the team's read failed, the detail stays as it was last read")
    func resolution() {
        let kept = project("app#1")
        let other = project("app#2")
        #expect(UnitProjectDetail.resolve(key: kept.key, in: [kept, other], lastRead: kept, isWhole: true) == .shown(kept))
        #expect(UnitProjectDetail.resolve(key: kept.key, in: [other], lastRead: kept, isWhole: true) == .closed)
        #expect(UnitProjectDetail.resolve(key: kept.key, in: [other], lastRead: kept, isWhole: false) == .shown(kept))
        let changed = project("app#1", children: [.done, .done])
        #expect(UnitProjectDetail.resolve(key: kept.key, in: [changed], lastRead: kept, isWhole: false) == .shown(changed), "a project that changed shows what it is now")
    }
}
