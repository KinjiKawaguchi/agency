@testable import AgencyModel
import Testing

@Suite("Where the タスク tab draws an open task and project")
struct UnitDetailStackTests {
    @Test("on a phone a task opened from the list is one screen pushed over it, with no way back of its own beside the bar's")
    func taskOverList() {
        let stack = UnitDetailStack(isStacked: true, project: nil, task: "app/app#7")
        #expect(stack.placement == .pushed)
        #expect(stack.pushesTaskOverList && !stack.pushesTaskOverProject && !stack.pushesProject)
        #expect(!stack.hasWayBackInPage)
    }

    @Test("on a phone a task opened from a project is pushed over the project's screen, so one step back is the project")
    func taskOverProject() {
        let stack = UnitDetailStack(isStacked: true, project: "app/app#1", task: "app/app#7")
        #expect(stack.pushesProject && stack.pushesTaskOverProject)
        #expect(!stack.pushesTaskOverList, "the task is never pushed twice")
    }

    @Test("on a phone a project alone is pushed over the list")
    func projectAlone() {
        let stack = UnitDetailStack(isStacked: true, project: "app/app#1", task: nil)
        #expect(stack.pushesProject && !stack.pushesTaskOverProject && !stack.pushesTaskOverList)
    }

    @Test("with nothing open nothing is pushed: the list is the screen")
    func nothingOpen() {
        let stack = UnitDetailStack(isStacked: true, project: nil, task: nil)
        #expect(!stack.pushesProject && !stack.pushesTaskOverProject && !stack.pushesTaskOverList)
    }

    @Test("beside the tree nothing is pushed: the detail takes the tab's place with its own way back")
    func besideTheTree() {
        for (project, task) in [(nil, "app/app#7"), ("app/app#1", nil), ("app/app#1", "app/app#7")] as [(String?, String?)] {
            let stack = UnitDetailStack(isStacked: false, project: project, task: task)
            #expect(stack.placement == .inTab)
            #expect(!stack.pushesProject && !stack.pushesTaskOverProject && !stack.pushesTaskOverList)
            #expect(stack.hasWayBackInPage)
        }
    }
}
