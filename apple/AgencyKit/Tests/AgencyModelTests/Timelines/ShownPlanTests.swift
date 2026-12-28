@testable import AgencyAPI
@testable import AgencyModel
import Foundation
import Testing

/// `minutes` after the start of these tests' day.
private func at(_ minutes: Int) -> Instant { Instant(Date(timeIntervalSince1970: 1_795_521_600 + Double(minutes) * 60)) }
private let now = at(120)
private func minutes(_ count: Double) -> TimeInterval { count * 60 }

private func step(
    _ id: String, _ state: StepState, spans: [StepSpan] = [], changedAt: Int = 60, isUnchanged: Bool = false, line: String? = nil, steps: [TimelineStep] = []
) -> TimelineStep {
    TimelineStep(id: id, title: id, state: state, line: line, changedAt: at(changedAt), isUnchanged: isUnchanged, spans: spans, steps: steps)
}

private func done(_ id: String) -> TimelineStep { step(id, .done, spans: [StepSpan(state: .doing, from: at(0), to: at(5))]) }

private func plan(_ steps: [TimelineStep], runs: [BackgroundRun] = [], requests: [StepRequest] = [], since: Int = -60) -> ShownPlan {
    ShownPlan(AgentTimeline(name: "builder", steps: steps, runs: runs, requests: requests), generatedAt: now, since: at(since))!
}

private func stepsOf(_ rows: [ShownRow]) -> [ShownStep] {
    rows.compactMap { row -> ShownStep? in
        guard case .step(let step) = row else { return nil }
        return step
    }
}

@Suite("The times of a step, worked out against the time of the answer")
struct ShownPlanTests {
    @Test("a step being done is counted from when it began to the answer")
    func doing() throws {
        let one = try #require(stepsOf(plan([step("a", .doing, spans: [StepSpan(state: .doing, from: at(80))])]).rows).first)
        #expect(one.duration == minutes(40) && one.begunAt == at(80) && one.endedAt == nil && one.held == nil)
    }

    @Test("a done step is counted from its first time to its last")
    func over() throws {
        let spans = [StepSpan(state: .doing, from: at(0), to: at(5)), StepSpan(state: .doing, from: at(30), to: at(40))]
        let one = try #require(stepsOf(plan([step("a", .done, spans: spans)]).rows).first)
        #expect(one.duration == minutes(40) && one.endedAt == at(40))
    }

    @Test("a waiting step has waited since the wait that has not ended")
    func waiting() throws {
        let spans = [StepSpan(state: .waiting, from: at(0), to: at(10)), StepSpan(state: .waiting, from: at(90))]
        let one = try #require(stepsOf(plan([step("a", .waiting, spans: spans, changedAt: 110)]).rows).first)
        #expect(one.kind == .waiting && one.held == minutes(30))
    }

    @Test("a waiting step with no wait still going has waited since its last change")
    func waitingNoLonger() {
        let spans = [StepSpan(state: .waiting, from: at(0), to: at(10))]
        #expect(stepsOf(plan([step("a", .waiting, spans: spans, changedAt: 110)]).rows).first?.held == minutes(10))
    }

    @Test("a step being done that the node finds unchanged is said so, without its line")
    func unchanged() throws {
        let one = try #require(stepsOf(plan([step("a", .doing, changedAt: 75, isUnchanged: true, line: "reading")]).rows).first)
        #expect(one.kind == .unchanged && one.line == nil && one.held == minutes(45))
    }

    @Test("a pause is counted from the last change")
    func paused() {
        #expect(stepsOf(plan([step("a", .paused, changedAt: 115)]).rows).first?.held == minutes(5))
    }

    @Test("a step made of steps has no time of its own until it is over, and no line or wait")
    func parent() throws {
        let parts = [step("b", .doing, spans: [StepSpan(state: .doing, from: at(60))])]
        let one = try #require(stepsOf(plan([step("a", .waiting, spans: [StepSpan(state: .doing, from: at(60))], line: "x", steps: parts)]).rows).first)
        #expect(one.duration == nil && one.line == nil && one.held == nil)
    }

    @Test("a step that has not begun has no time")
    func todo() throws {
        let one = try #require(stepsOf(plan([step("a", .todo)]).rows).first)
        #expect(one.duration == nil && one.begunAt == nil && !one.mayHaveBegunEarlier)
    }

    @Test("a first time that is not later than what the answer reaches back to may not be where the step began", arguments: [(40, true), (50, true), (51, false)])
    func reach(from: Int, earlier: Bool) throws {
        let one = try #require(stepsOf(plan([step("a", .doing, spans: [StepSpan(state: .doing, from: at(from))])], since: 50).rows).first)
        #expect(one.mayHaveBegunEarlier == earlier)
    }

    @Test("a step says whether a text of it was left out")
    func withheld() {
        let kept = TimelineStep(id: "a", state: .todo, isWithheld: true, changedAt: at(1))
        #expect(stepsOf(plan([kept, step("b", .todo)]).rows).map(\.isWithheld) == [true, false])
    }

    @Test("an agent that cannot be read has no plan, not an empty one")
    func unreadable() {
        #expect(ShownPlan(AgentTimeline(name: "builder", isUnreadable: true), generatedAt: now, since: at(0)) == nil)
        #expect(ShownPlan(AgentTimeline(name: "builder"), generatedAt: now, since: at(0))?.rows == [])
    }
}

@Suite("What of a plan is on the screen")
struct ShownPlanRowTests {
    @Test("a step given up before it began is left out, and one with time spent on it stays")
    func dropped() {
        let spent = step("b", .dropped, spans: [StepSpan(state: .doing, from: at(0), to: at(40))])
        let shown = plan([step("a", .dropped), spent, step("c", .todo)])
        #expect(shown.rows.map(\.id) == ["b", "c"])
        #expect(shown.progress == PlanProgress(done: 0, total: 1))
    }

    @Test(
        "four or more done steps at the head are folded, all but the last",
        arguments: [(["a", "b", "c"], ["a", "b", "c", "z"]), (["a", "b", "c", "d"], ["fold:a", "d", "z"])])
    func folded(ids: [String], shown: [String]) {
        #expect(plan(ids.map(done) + [step("z", .todo)]).rows.map(\.id) == shown)
    }

    @Test("a list of only done steps is folded from six")
    func allDone() {
        #expect(plan(["a", "b", "c", "d", "e"].map(done)).rows.count == 5)
        #expect(plan(["a", "b", "c", "d", "e", "f"].map(done)).rows.map(\.id) == ["fold:a", "f"])
    }

    @Test("the folded steps count in the progress")
    func foldedProgress() throws {
        let shown = plan(["a", "b", "c", "d"].map(done) + [step("z", .todo)])
        guard case .fold(_, let hidden) = try #require(shown.rows.first) else {
            Issue.record("the first row is no fold")
            return
        }
        #expect(hidden.map(\.id) == ["a", "b", "c"])
        #expect(shown.progress == PlanProgress(done: 4, total: 5))
    }

    @Test("a run and an open request are on their step, at any depth")
    func runsAndRequests() throws {
        let runs = [BackgroundRun(id: "r1", text: "tests", step: "b", from: at(110)), BackgroundRun(id: "r2", step: "b", from: at(60), to: at(63))]
        let shown = plan([step("a", .doing, steps: [step("b", .doing)])], runs: runs, requests: [StepRequest(id: "r-9", step: "b")])
        let outer = try #require(stepsOf(shown.rows).first)
        let inner = try #require(stepsOf(outer.steps).first)
        #expect(inner.runs == [ShownRun(id: "r1", text: "tests", isRunning: true, duration: minutes(10)), ShownRun(id: "r2", text: nil, isRunning: false, duration: minutes(3))])
        #expect(inner.requests == ["r-9"])
        #expect(shown.runs == [])
    }

    @Test("a run of no step on the screen is kept apart")
    func looseRuns() {
        let shown = plan([step("a", .dropped)], runs: [BackgroundRun(id: "r1", from: at(119)), BackgroundRun(id: "r2", step: "a", from: at(118))])
        #expect(shown.runs.map(\.id) == ["r1", "r2"])
    }
}
