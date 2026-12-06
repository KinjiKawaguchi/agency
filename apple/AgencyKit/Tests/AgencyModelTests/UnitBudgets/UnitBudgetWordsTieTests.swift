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

    /// Words of the web's budget tab that a later part of this tab draws (the subscriptions).
    private static let notBuilt: Set<String> = [
        "subscriptions",
        "allowance", "threshold", "usageLabel", "thresholdLabel", "thisNode", "home", "readableLess", "unreadable", "notShared", "notSupported",
        "couldNotRead", "notShown", "cannotShare", "noSubscriptions", "unavailable", "unsupported",
    ]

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
