@testable import AgencyAPI
@testable import AgencyModel
import Foundation
import Testing

@Suite("What the owner types as a unit's budget, and what stands above it")
struct UnitBudgetDraftTests {
    @Test("a draft is whole dollars: digits and nothing else", arguments: [
        ("500", 500), ("0", 0), ("007", 7), ("1000000", 1_000_000),
    ])
    func amounts(draft: String, expected: Int) {
        #expect(UnitBudgetDraft.amount(of: draft) == expected)
    }

    @Test("an empty draft, a sign, a fraction, an exponent, a space or a digit of another script is no amount", arguments: [
        "", " ", "-5", "+5", "5.0", "5,000", "1e3", "0x10", " 5", "5 ", "５００", "٥", "9007199254740992", "99999999999999999999",
    ])
    func notAmounts(draft: String) {
        #expect(UnitBudgetDraft.amount(of: draft) == nil)
    }

    @Test("the largest count the app takes is an amount and the next is not")
    func theEnd() {
        #expect(UnitBudgetDraft.amount(of: "9007199254740991") == 9_007_199_254_740_991)
        #expect(UnitBudgetDraft.amount(of: "9007199254740992") == nil)
    }

    @Test("a change is sent only for an amount that is not the budget the unit has already")
    func canSend() {
        #expect(UnitBudgetDraft.canSend(amount: 800, current: 500))
        #expect(UnitBudgetDraft.canSend(amount: 0, current: 500))
        #expect(UnitBudgetDraft.canSend(amount: 800, current: nil))
        #expect(!UnitBudgetDraft.canSend(amount: 500, current: 500))
        #expect(!UnitBudgetDraft.canSend(amount: nil, current: 500))
        #expect(!UnitBudgetDraft.canSend(amount: nil, current: nil))
    }

    private static let tree = UnitTree(units: [
        ChartUnit(id: "top", label: "Top", parent: nil, team: nil, holds: ChartHolds(people: 0, agents: 0)),
        ChartUnit(id: "dev", label: "Dev", parent: "top", team: nil, holds: ChartHolds(people: 0, agents: 0)),
        ChartUnit(id: "ops", label: "Ops", parent: "top", team: nil, holds: ChartHolds(people: 0, agents: 0)),
        ChartUnit(id: "qa", label: "QA", parent: "top", team: nil, holds: ChartHolds(people: 0, agents: 0)),
    ])

    private static func budgets(_ caps: [String: Int?], leaving: Set<String> = []) -> UnitBudgets {
        UnitBudgets(
            org: "acme", weekStart: "2026-11-30", total: UnitBudget(unit: nil, capUsd: nil, spentUsd: 0, state: nil),
            units: caps.filter { !leaving.contains($0.key) }.map { UnitBudget(unit: $0.key, capUsd: $0.value, spentUsd: 0, state: nil) }
        )
    }

    @Test("the top unit has nothing above it")
    func top() {
        #expect(UnitBudgetDraft.parent(of: "top", in: Self.tree, budgets: Self.budgets(["top": 1000, "dev": nil, "ops": nil, "qa": nil])) == .top)
    }

    @Test("the unit above says its budget and what its other units below were given; a unit with none was given nothing")
    func above() {
        let budgets = Self.budgets(["top": 1000, "dev": 300, "ops": 200, "qa": nil])
        #expect(UnitBudgetDraft.parent(of: "dev", in: Self.tree, budgets: budgets) == .budget(label: "Top", cap: 1000, others: 200))
        #expect(UnitBudgetDraft.parent(of: "qa", in: Self.tree, budgets: budgets) == .budget(label: "Top", cap: 1000, others: 500))
    }

    @Test("a unit above with no budget says so")
    func unset() {
        #expect(UnitBudgetDraft.parent(of: "dev", in: Self.tree, budgets: Self.budgets(["top": nil, "dev": nil, "ops": 200, "qa": nil])) == .unset(label: "Top"))
    }

    @Test("an answer that lacks the unit above, a unit beside it, or the unit itself says nothing of what is above")
    func lacking() {
        let all: [String: Int?] = ["top": 1000, "dev": 300, "ops": 200, "qa": nil]
        #expect(UnitBudgetDraft.parent(of: "dev", in: Self.tree, budgets: Self.budgets(all, leaving: ["top"])) == nil)
        #expect(UnitBudgetDraft.parent(of: "dev", in: Self.tree, budgets: Self.budgets(all, leaving: ["ops"])) == nil)
        #expect(UnitBudgetDraft.parent(of: "nobody", in: Self.tree, budgets: Self.budgets(all)) == nil)
    }

    @Test("a draft that gives more than the unit above has is told, and exactly at its budget is not")
    func over() {
        let parent = UnitBudgetDraft.Parent.budget(label: "Top", cap: 1000, others: 200)
        #expect(parent.notice(for: 800) == nil)
        #expect(parent.notice(for: 801) == Ja.UnitBudgetEditor.draftOver("$1,001", "$1,000"))
        #expect(parent.notice(for: nil) == nil)
        #expect(UnitBudgetDraft.Parent.top.notice(for: 5_000_000) == nil)
        #expect(UnitBudgetDraft.Parent.unset(label: "Top").notice(for: 5_000_000) == nil)
    }

    @Test("the sentence under the field is the web's for each place")
    func sentences() {
        #expect(UnitBudgetDraft.Parent.top.sentence == Ja.UnitBudgetEditor.root)
        #expect(UnitBudgetDraft.Parent.unset(label: "Top").sentence == Ja.UnitBudgetEditor.parentUnset("Top"))
        #expect(UnitBudgetDraft.Parent.budget(label: "Top", cap: 1000, others: 200).sentence == Ja.UnitBudgetEditor.parent("Top", "$1,000", "$200"))
    }
}
