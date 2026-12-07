@testable import AgencyModel
import Foundation
import Testing

/// The words of setting and removing a unit's budget are the web's, letter for letter, read from `web/src/i18n/ja/unitBudgetEditor.ts`. A word the web has that the app has not drawn is in `notBuilt`;
/// a key in neither list fails.
@Suite("The budget editor's words are the web's")
struct UnitBudgetEditorWordsTieTests {
    private static func built() -> [(key: String, args: [String], app: String)] {
        [
            ("setBudget", [], Ja.UnitBudgetEditor.setBudget),
            ("editBudget", [], Ja.UnitBudgetEditor.editBudget),
            ("budgetSheetTitle", ["U"], Ja.UnitBudgetEditor.sheetTitle("U")),
            ("budgetInput", [], Ja.UnitBudgetEditor.input),
            ("budgetInvalid", [], Ja.UnitBudgetEditor.invalid),
            ("budgetRoot", [], Ja.UnitBudgetEditor.root),
            ("budgetParentUnset", ["P"], Ja.UnitBudgetEditor.parentUnset("P")),
            ("budgetParent", ["P", "C", "O"], Ja.UnitBudgetEditor.parent("P", "C", "O")),
            ("budgetDraftOver", ["T", "C"], Ja.UnitBudgetEditor.draftOver("T", "C")),
            ("requestBudgetChange", [], Ja.UnitBudgetEditor.request),
            ("cancelBudgetChange", [], Ja.UnitBudgetEditor.cancel),
            ("removeBudget", [], Ja.UnitBudgetEditor.remove),
            ("waitingSignature", [], Ja.UnitBudgetEditor.waitingSignature),
            ("budgetSetting", ["A"], Ja.UnitBudgetEditor.setting("A")),
            ("budgetRemoving", [], Ja.UnitBudgetEditor.removing),
            ("budgetStays", ["A"], Ja.UnitBudgetEditor.stays("A")),
            ("budgetStaysUnset", [], Ja.UnitBudgetEditor.staysUnset),
            ("budgetInInbox", [], Ja.UnitBudgetEditor.inInbox),
            ("budgetBusy", [], Ja.UnitBudgetEditor.busy),
            ("heldOverAllocation", [], Ja.UnitBudgetEditor.heldOverAllocation),
            ("heldOverAllocationDetail", ["G", "C"], Ja.UnitBudgetEditor.heldOverAllocationDetail("G", "C")),
            ("overAllocation", [], Ja.UnitBudgetEditor.overAllocation),
            ("overAllocationDetail", ["G", "C"], Ja.UnitBudgetEditor.overAllocationDetail("G", "C")),
        ]
    }

    private static let notBuilt: Set<String> = []

    @Test("each word is the web's, read from the web's file")
    func same() throws {
        let differences = try WebWords.named("unitBudgetEditor").mismatches(Self.built())
        #expect(differences.isEmpty, Comment(rawValue: differences.joined(separator: "\n")))
    }

    @Test("every word the web has is built or listed as not built yet")
    func accountedFor() throws {
        let web = try WebWords.named("unitBudgetEditor")
        let known = Set(Self.built().map(\.key)).union(Self.notBuilt)
        let unnamed = web.entries.keys.filter { !known.contains($0) }.sorted()
        #expect(unnamed.isEmpty, Comment(rawValue: "not built and not listed: \(unnamed.joined(separator: ", "))"))
    }
}
