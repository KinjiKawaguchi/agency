@testable import AgencyAPI
@testable import AgencyModel
import Foundation
import Testing

private final class RuntimeNamedTeams: TeamSnapshotSource, @unchecked Sendable {
    let me: Me
    let reported: String

    init(me: String, reported: String) {
        self.me = try! JSONDecoder().decode(Me.self, from: Data(me.utf8))
        self.reported = reported
    }

    func me() async throws -> Me { me }

    /// The team's runtime reports `reported` as its label, as one does that is run by a unit it names by its id.
    func teamSnapshot(org: String, team: String) async throws -> TeamSnapshot {
        let view: [String: Any] = [
            "org": org, "team": team, "label": reported, "generatedAt": "2026-11-24T12:00:00Z",
            "people": [[String: Any]](), "requests": [[String: Any]](), "work": [[String: Any]](), "epics": [[String: Any]](),
        ]
        let body: [String: Any] = ["view": view, "mine": [String](), "waitingOnViewer": [String](), "source": ["kind": "local"], "viewer": "owner"]
        return try JSONDecoder().decode(TeamSnapshot.self, from: JSONSerialization.data(withJSONObject: body))
    }
}

private func account(label: String) -> String {
    #"{"account":{"id":"alice","label":"ALICE","fingerprint":"f"},"funding":[],"orgs":[{"id":"agency","isRoot":true,"label":"Agency","teams":[{"id":"seal","label":"\#(label)","location":"local","viewer":"owner"}]}]}"#
}

/// A team is named on the screens by what the account's list of teams calls it: the unit's label, where the team's runtime reports the unit's id.
@MainActor
@Suite("What a team is called")
struct TeamNameTests {
    @Test("the account's name for a team is the one the screens use, over the id its runtime reports")
    func theAccountsNameWins() async {
        let store = PeopleStore(source: RuntimeNamedTeams(me: account(label: "リクエスト画面開発チーム"), reported: "seal"), retry: .never)
        await store.refresh()
        #expect(store.sections.first?.team.view.label == "リクエスト画面開発チーム")
        #expect(store.sections.first?.title == Ja.People.team("リクエスト画面開発チーム"))
    }

    @Test("where the account's list has no name for a team, the runtime's is used, and the id last")
    func fallbacks() {
        let named = try! JSONDecoder().decode(TeamRef.self, from: Data(#"{"id":"seal","label":"  ","location":"local"}"#.utf8))
        #expect(TeamReader.name(of: named, reported: "Seal team") == "Seal team")
        #expect(TeamReader.name(of: named, reported: " ") == "seal")
        let given = try! JSONDecoder().decode(TeamRef.self, from: Data(#"{"id":"seal","label":"リクエスト画面開発チーム","location":"local"}"#.utf8))
        #expect(TeamReader.name(of: given, reported: "seal") == "リクエスト画面開発チーム")
    }
}
