@testable import AgencyAPI
@testable import AgencyModel
import Foundation
import Testing

@Suite("A task's detail")
struct UnitTaskDetailTests {
    private func task(
        _ ref: String = "app#7", status: TicketStatus = .inProgress, priority: TicketPriority? = nil, effective: TicketPriority? = nil, assignee: String? = nil, points: Int? = nil,
        pullRequests: [OpenPullRequest] = [], project: ProjectRef? = nil
    ) -> UnitTask {
        let ticket = Ticket(ref: ref, title: "Sign in again", status: status, assignee: assignee, points: points, priority: priority, effectivePriority: effective, pullRequests: pullRequests)
        return UnitTask(key: UnitTaskItems.key(team: "app", ref: ref), team: "app", ticket: ticket, project: project)
    }

    @Test("the seven lines are in the web's order, and the points line is there only when the node gave points")
    func lines() {
        let full = UnitTaskDetail(task: task(effective: .high, assignee: "builder", points: 5, project: ProjectRef(key: "app/app#1", title: "Forms")), teamName: "App")
        #expect(full.properties.map(\.label) == ["状態", "優先度", "担当", "プロジェクト", "チーム", "ポイント", "プルリクエスト"])
        #expect(full.properties.map(\.words) == ["作業中", "高", "builder", "Forms", "App", "5", "なし"])
        let bare = UnitTaskDetail(task: task(), teamName: "App")
        #expect(bare.properties.map(\.label) == ["状態", "優先度", "担当", "プロジェクト", "チーム", "プルリクエスト"], "no points from the node: no line, and never a 0")
        #expect(bare.ref == "app#7" && bare.title == "Sign in again")
    }

    @Test("what the node leaves out says what the absence means, in the words the list and the board use")
    func absences() {
        let bare = UnitTaskDetail(task: task(), teamName: "App")
        #expect(bare.properties[1].words == Ja.UnitTasks.priority(nil) && bare.properties[2].words == Ja.UnitTasks.Row.unassigned && bare.properties[3].words == Ja.UnitTasks.Detail.none)
        #expect(task().assigneeWords == Ja.UnitTasks.Row.unassigned && task(assignee: "builder").assigneeWords == "builder")
    }

    @Test("a priority that is the project's says so once, and one of the task's own says nothing more")
    func priorityNote() {
        let own = UnitTaskDetail(task: task(priority: .low, effective: .low), teamName: "App")
        #expect(own.properties[1].note == nil)
        let fromProject = UnitTaskDetail(task: task(effective: .high), teamName: "App")
        #expect(fromProject.properties[1].note == Ja.UnitTasks.Detail.effectiveFromProject("高"))
        #expect(UnitTaskDetail(task: task(), teamName: "App").properties[1].note == nil, "no priority from anywhere: nothing counts")
    }

    @Test("pull requests are counted as the node gave them: open ones, and none is none")
    func pullRequests() {
        let two = [OpenPullRequest(repo: "acme/app", number: 1, title: "A"), OpenPullRequest(repo: "acme/app", number: 2, title: "B")]
        #expect(UnitTaskDetail(task: task(pullRequests: two), teamName: "App").properties.last?.words == "2 件が開いています")
        #expect(UnitTaskDetail(task: task(), teamName: "App").properties.last?.words == "なし")
    }

    @Test("a state this app does not know says so")
    func unknownState() {
        #expect(UnitTaskDetail(task: task(status: .unknown), teamName: "App").properties[0].words == "このページが知らない状態")
    }

    @Test("a task that the whole answer no longer has closes the detail; while the team's read failed, the detail stays as it was last read")
    func resolution() {
        let kept = task("app#7")
        let other = task("app#8")
        #expect(UnitTaskDetail.resolve(key: kept.key, in: [kept, other], lastRead: nil, isWhole: true) == .shown(kept))
        #expect(UnitTaskDetail.resolve(key: kept.key, in: [other], lastRead: kept, isWhole: true) == .closed)
        #expect(UnitTaskDetail.resolve(key: kept.key, in: [other], lastRead: kept, isWhole: false) == .shown(kept))
        #expect(UnitTaskDetail.resolve(key: kept.key, in: [other], lastRead: nil, isWhole: false) == .closed, "nothing was read of it: nothing to keep")
        var changed = task("app#7", status: .done)
        changed = UnitTask(key: kept.key, team: "app", ticket: changed.ticket, project: nil)
        #expect(UnitTaskDetail.resolve(key: kept.key, in: [changed], lastRead: kept, isWhole: false) == .shown(changed), "a task that changed shows what it is now")
    }
}
