@testable import AgencyModel
import Foundation
import Testing

/// The unit page decides which tabs a viewer sees, once, from what each tab needs (the web's `UnitPage`, #1604): a tab the node says is not for the viewer is not offered
/// and not mentioned, one whose read failed for another reason stays, and a missing answer holds the row only for a while.
@Suite("The tabs of a unit's page")
struct UnitTabsTests {
    private func row(_ answers: [UnitTab: TabAccess] = [:], waitedOut: Bool = false) -> UnitTabRow {
        UnitTabRow(access: { answers[$0] ?? .available }, hasWaitedOut: waitedOut)
    }

    @Test("every tab is offered, in the fixed order, to a viewer who may have them all")
    func everyone() {
        let all = row()
        #expect(all.tabs == [.state, .tasks, .budget, .goal, .results] && all.isReady)
    }

    @Test("a tab that is not for the viewer is out of the row, the others keep their order")
    func hidden() {
        #expect(row([.tasks: .none, .budget: .none]).tabs == [.state, .goal, .results])
        #expect(row([.state: .none]).tabs == [.tasks, .budget, .goal, .results])
    }

    @Test("a read that failed for another reason keeps the tab, and a tab awaiting its answer is kept too")
    func keptWhenNotRefused() {
        #expect(row([.budget: .unknown]).tabs.contains(.budget))
        #expect(row([.budget: .loading]).tabs.contains(.budget))
    }

    @Test("no row while an answer is awaited, then the whole row; a slow read holds it only until the wait is over")
    func waiting() {
        #expect(!row([.tasks: .loading]).isReady)
        #expect(row([.tasks: .available]).isReady)
        #expect(row([.tasks: .unknown]).isReady, "a failed read is an answer")
        #expect(row([.tasks: .loading], waitedOut: true).isReady && row([.tasks: .loading], waitedOut: true).tabs.contains(.tasks), "the tab not heard of is kept")
        #expect(UnitTabRow.patience == .seconds(6))
    }

    @Test("the tab asked for is shown when the viewer may have it, else the first they may have, and none when they may have none")
    func shown() {
        let limited = row([.state: .none, .tasks: .none])
        #expect(limited.shown(requested: .budget) == .budget)
        #expect(limited.shown(requested: .tasks) == .budget, "a hidden tab opens the first visible one")
        #expect(limited.shown(requested: nil) == .budget)
        #expect(row().shown(requested: nil) == .state)
        let none = row([.state: .none, .tasks: .none, .budget: .none, .goal: .none, .results: .none])
        #expect(none.tabs.isEmpty && none.shown(requested: .state) == nil)
    }

    @Test("the shown tab's content is drawn as soon as its own answer is in, though the row still waits for the others")
    func drawnWithItsOwnAnswer() {
        let budgetLoading = row([.budget: .loading])
        #expect(!budgetLoading.isReady && budgetLoading.drawn(requested: nil) == .state, "状態 is drawn at once while 予算 is awaited")
        #expect(budgetLoading.drawn(requested: .state) == .state && budgetLoading.drawn(requested: .goal) == .goal)
        #expect(budgetLoading.drawn(requested: .budget) == nil, "a tab whose own answer is awaited has nothing to draw yet")
        #expect(row([.budget: .loading], waitedOut: true).drawn(requested: .budget) == .budget, "once the wait is over, the frame says what is the matter")
        #expect(row([.budget: .unknown]).drawn(requested: .budget) == .budget, "a failed read is an answer")
        #expect(row([.state: .loading]).drawn(requested: nil) == nil, "the first tab is not drawn while its own answer is awaited")
        #expect(row([.state: .none, .tasks: .none]).drawn(requested: .tasks) == .budget)
    }
}
