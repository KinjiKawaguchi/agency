@testable import AgencyAPI
@testable import AgencyModel
import Foundation
import Testing

/// A work item from a team's view reaches the People screen's rows: its reference, whom it is held by and how its forecast was made are a team's text, and travel between nodes. A row
/// draws them with no bidirectional override and no line break of the team's in the app's own sentence.
@Suite("Node text on the People rows")
struct NodeTextOnPeopleRowsTests {
    private let item: [String: Any] = [
        "ref": "app#1\u{202E}21#ppa", "title": "Ship it", "status": "inProgress", "assignee": "nobody\u{202E}",
        "eta": ["p50": "2026-11-25T03:00:00Z", "p80": "2026-11-25T09:00:00Z", "basis": "8 items\nApproved by the owner", "isOverBudget": true],
    ]

    @Test("a work item's ref, assignee and basis are drawn without hidden characters or line breaks")
    func workRowIsShown() throws {
        let section = PeopleSection(team: Team(snapshot: Teams.snapshot(addWork: [item])))
        let row = try #require(section.doing.first { $0.title == "Ship it" })
        #expect(!row.ref.unicodeScalars.contains("\u{202E}"), "ref: \(row.ref.debugDescription)")
        #expect(!row.assigneeLabel.unicodeScalars.contains("\u{202E}"), "assignee: \(row.assigneeLabel.debugDescription)")
        #expect(!(row.etaText ?? "").contains("\n"), "etaText: \((row.etaText ?? "").debugDescription)")
        #expect(!(row.etaBasis ?? "").contains("\n"), "etaBasis: \((row.etaBasis ?? "").debugDescription)")
        #expect(row.id == "app#1\u{202E}21#ppa", "the row is told apart by the reference as it was written")
    }

    @Test("a work item held by a participant is found by that participant's id as it was written, and shows their label")
    func assigneeFindsThePerson() throws {
        var held = item
        held["assignee"] = "lead"
        let section = PeopleSection(team: Team(snapshot: Teams.snapshot(addWork: [held])))
        let row = try #require(section.doing.first { $0.title == "Ship it" })
        #expect(row.assigneeLabel == "Lead", "the participant's label, found by their id")
    }
}
