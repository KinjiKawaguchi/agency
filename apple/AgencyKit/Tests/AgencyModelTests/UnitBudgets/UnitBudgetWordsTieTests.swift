@testable import AgencyModel
import Foundation
import Testing

/// The 予算 tab's words are the web's, letter for letter, read from `web/src/i18n/ja/unitBudget.ts`. A word the web has that the app has not drawn yet is in `notBuilt`; a key in neither list fails.
@Suite("The budget tab's words are the web's")
struct UnitBudgetWordsTieTests {
    private static func built() -> [(key: String, args: [String], app: String)] {
        [
            ("weekly", [], Ja.UnitBudget.weekly),
            ("cap", ["C"], Ja.UnitBudget.cap("C")),
            ("capPercent", ["C"], Ja.UnitBudget.capPercent("C")),
            ("spentTotal", ["S"], Ja.UnitBudget.spentTotal("S")),
            ("spentAgainst", ["C", "S"], Ja.UnitBudget.spentAgainst("C", "S")),
            ("remaining", ["R"], Ja.UnitBudget.remaining("R")),
            ("beyond", ["B"], Ja.UnitBudget.beyond("B")),
            ("overSpend", [], Ja.UnitBudget.overSpend),
            ("overSpendDetail", ["C", "S"], Ja.UnitBudget.overSpendDetail("C", "S")),
            ("since", ["D"], Ja.UnitBudget.since("D")),
            ("noBudget", [], Ja.UnitBudget.noBudget),
            ("partial", [], Ja.UnitBudget.partial),
            ("noSpend", [], Ja.UnitBudget.noSpend),
            ("differentWeeks", ["N"], Ja.UnitBudget.differentWeeks("N")),
            ("unread", ["N"], Ja.UnitBudget.unread("N")),
            ("breakdown", [], Ja.UnitBudget.breakdown),
            ("breakdownHint", [], Ja.UnitBudget.breakdownHint),
            ("self", [], Ja.UnitBudget.ownSpend),
            ("total", ["T"], Ja.UnitBudget.total("T")),
            ("share", ["A", "T"], Ja.UnitBudget.share("A", "T")),
            ("subscriptions", [], Ja.UnitBudget.subscriptions),
            ("allowance", [], Ja.UnitBudget.allowance),
            ("threshold", ["P"], Ja.UnitBudget.threshold("P")),
            ("usageLabel", ["P"], Ja.UnitBudget.usageLabel("P")),
            ("thresholdLabel", ["U", "T"], Ja.UnitBudget.thresholdLabel("U", "T")),
            ("thisNode", [], Ja.UnitBudget.thisNode),
            ("home", [], Ja.UnitBudget.home),
            ("readableLess", [], Ja.UnitBudget.readableLess),
            ("unreadable", [], Ja.UnitBudget.unreadable),
            ("notShared", [], Ja.UnitBudget.notShared),
            ("notSupported", [], Ja.UnitBudget.notSupported),
            ("couldNotRead", [], Ja.UnitBudget.couldNotRead),
            ("notShown", [], Ja.UnitBudget.notShown),
            ("cannotShare", ["R"], Ja.UnitBudget.cannotShare("R")),
            ("noSubscriptions", [], Ja.UnitBudget.noSubscriptions),
            ("unavailable", [], Ja.UnitBudget.unavailable),
            ("allocation", [], Ja.UnitBudget.allocation),
            ("notSet", [], Ja.UnitBudget.notSet),
            ("unitCap", ["C"], Ja.UnitBudget.unitCap("C")),
            ("unitCapPercent", ["C"], Ja.UnitBudget.unitCapPercent("C")),
            ("givenTotal", ["G"], Ja.UnitBudget.givenTotal("G")),
            ("allocationEmpty", [], Ja.UnitBudget.allocationEmpty),
            ("allocationUncapped", [], Ja.UnitBudget.allocationUncapped),
            ("allocationWithin", ["C", "G", "R"], Ja.UnitBudget.allocationWithin("C", "G", "R")),
            ("allocationOver", ["C", "G"], Ja.UnitBudget.allocationOver("C", "G")),
            ("overAllocation", [], Ja.UnitBudget.overAllocation),
            ("overAllocationDetail", ["G", "C"], Ja.UnitBudget.overAllocationDetail("G", "C")),
        ]
    }

    /// Words of the web's budget tab that the app does not draw: `unsupported` replaces the whole tab on the web when the node offers none of its reads, and the app then offers no tab;
    /// `shares`, `notGiven` and `direct` are of the web's one list of the units below, which the app still draws as the split and the spend apart.
    /// `foldPlans` and `morePlans` control the web's folded list of subscriptions.
    private static let notBuilt: Set<String> = ["direct", "notGiven", "shares", "unsupported", "foldPlans", "morePlans"]

    @Test("each word of the tab is the web's, read from the web's file")
    func same() throws {
        let differences = try WebWords.named("unitBudget").mismatches(Self.built())
        #expect(differences.isEmpty, Comment(rawValue: differences.joined(separator: "\n")))
    }

    @Test("every word the web has is built or listed as not built yet")
    func accountedFor() throws {
        let web = try WebWords.named("unitBudget")
        let known = Set(Self.built().map(\.key)).union(Self.notBuilt)
        let unnamed = web.entries.keys.filter { !known.contains($0) }.sorted()
        #expect(unnamed.isEmpty, Comment(rawValue: "not built and not listed: \(unnamed.joined(separator: ", "))"))
        let gone = Self.notBuilt.filter { web.entries[$0] == nil }.sorted()
        #expect(gone.isEmpty, Comment(rawValue: "listed as not built, and the web has no such word: \(gone.joined(separator: ", "))"))
    }
}
