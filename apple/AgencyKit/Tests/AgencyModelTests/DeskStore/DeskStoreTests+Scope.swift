@testable import AgencyAPI
import AgencyProtocol
@testable import AgencyModel
import Foundation
import Testing

/// The desk opened on one team (from the chart of people and agents): its requests alone, said so, and a team the account does not have said and not drawn empty.
extension DeskStoreTests {
    nonisolated private static let here = #filePath

    /// The sample team's answer, as the team `team` of `org`: its requests are the team's own, with their own keys.
    nonisolated private static func snapshot(of org: String, _ team: String) -> TeamSnapshot {
        // Tests/AgencyModelTests/DeskStore/<file>.swift: six levels up is the repository root (the fixtures' own helper counts from a file one level higher).
        var root = URL(fileURLWithPath: Self.here)
        for _ in 0..<6 { root.deleteLastPathComponent() }
        let sample = try! Data(contentsOf: root.appendingPathComponent("testdata/client/team-snapshot-local.json"))
        var json = try! JSONSerialization.jsonObject(with: sample) as! [String: Any]
        var view = json["view"] as! [String: Any]
        view["org"] = org
        view["team"] = team
        view["label"] = "Team \(team) of \(org)"
        json["view"] = view
        return try! JSONDecoder().decode(TeamSnapshot.self, from: JSONSerialization.data(withJSONObject: json))
    }

    /// An account with two orgs, `acme` (teams `app` and `web`) and `lab` (team `app`), each team with the sample's two requests.
    private func readTwoOrgs(failing: String? = nil) async throws -> DeskStore {
        let me = """
        {"account":{"fingerprint":"x","id":"alice","label":"A"},"funding":[],"orgs":[
        {"id":"acme","isRoot":true,"label":"Acme","teams":[{"id":"app","label":"app","location":"local","viewer":"owner"},{"id":"web","label":"web","location":"local","viewer":"owner"}]},
        {"id":"lab","isRoot":true,"label":"Lab","teams":[{"id":"app","label":"app","location":"local","viewer":"owner"}]}]}
        """
        source.set(me: .success(try JSONDecoder().decode(Me.self, from: Data(me.utf8))))
        source.set { org, team in
            if "\(org)/\(team)" == failing { throw NodeError.http(status: 503, message: "no replica yet") }
            return Self.snapshot(of: org, team)
        }
        let store = makeStore()
        await store.refresh()
        return store
    }

    @Test("asked for no team, the desk shows every team and says nothing")
    func noScope() async throws {
        let store = try await readTwoOrgs()
        #expect(store.scope(nil) == .all && store.scopedItems(nil) == store.items)
        #expect(store.items.count == 6 && Set(store.items.map(\.team)) == ["app", "web"])
    }

    @Test("asked for a team the account has, the desk shows that team's requests alone and says so, in the org that was asked for")
    func ownTeam() async throws {
        let store = try await readTwoOrgs()
        let scope = TeamScope(org: "acme", team: "web")
        #expect(store.scope(scope) == .team(label: "Team web of acme"))
        let shown = store.scopedItems(scope)
        #expect(shown.count == 2 && shown.allSatisfy { $0.org == "acme" && $0.team == "web" })
        #expect(store.scopedItems(TeamScope(org: "lab", team: "app")).allSatisfy { $0.org == "lab" && $0.team == "app" }, "the same team id in another org is another team")
        #expect(store.scopedItems(TeamScope(org: "lab", team: "app")).count == 2)
        // The summary line is the team's: the people and the requests of that one team, not of all six teams-worth.
        let all = store.situation
        let alone = store.scopedSituation(scope)
        #expect(all.total == 3 * alone.total && all.mine == 3 * alone.mine, "each of the three teams has the sample's people and requests: all \(all), alone \(alone)")
        #expect(alone.total > 0 && alone.mine > 0, "the sample has people and requests of the viewer's to count")
        #expect(store.scopedSituation(TeamScope(org: "nobody", team: "x")) == all, "a team that is not there is every team's")
    }

    @Test("asked for a team the account does not have, the desk says so with the id as asked, shown without what can reorder it, and shows every team")
    func missingTeam() async throws {
        let store = try await readTwoOrgs()
        for scope in [TeamScope(org: "acme", team: "nobody"), TeamScope(org: "nowhere", team: "app"), TeamScope(org: "lab", team: "web")] {
            #expect(store.scope(scope) == .missing(id: scope.team), "\(scope)")
            #expect(store.scopedItems(scope) == store.items, "a team that is not there is not drawn as an empty pile: \(scope)")
        }
        #expect(store.scope(TeamScope(org: "acme", team: "a\u{202E}b")) == .missing(id: NodeLabel.shown("a\u{202E}b")))
        #expect(!NodeLabel.shown("a\u{202E}b").contains("\u{202E}"))
    }

    @Test("a team the account has but that could not be read now is still its team: it is said as the one shown, with what is known of it, not as one that is not there")
    func unreadTeam() async throws {
        let store = try await readTwoOrgs(failing: "acme/web")
        let scope = TeamScope(org: "acme", team: "web")
        #expect(store.teamFailures["acme/web"] != nil)
        #expect(store.scope(scope) == .team(label: "web"))
        #expect(store.scopedItems(scope).isEmpty, "nothing of it is known: no request is made up, and the failure is shown by the desk as before")
    }

    @Test("before the desk has been read the team asked for is being read: nothing is said and no request is drawn")
    func beforeTheRead() {
        let store = makeStore()
        #expect(store.scope(TeamScope(org: "acme", team: "web")) == .reading)
        #expect(store.scopedItems(TeamScope(org: "acme", team: "web")).isEmpty && store.items.isEmpty)
        #expect(store.scope(nil) == .all, "nothing asked is every team")
    }

    @Test("during the first read the team asked for, still being read, shows no other team's request; one that has answered is shown at once; and a team that is not there is said only after the read")
    func whileTheFirstReadIsOn() async throws {
        let two = """
        {"account":{"fingerprint":"x","id":"alice","label":"A"},"funding":[],"orgs":[{"id":"acme","isRoot":true,"label":"Acme","teams":[
        {"id":"app","label":"app","location":"local","viewer":"owner"},{"id":"web","label":"web","location":"local","viewer":"owner"}]}]}
        """
        source.set(me: .success(try JSONDecoder().decode(Me.self, from: Data(two.utf8))))
        source.set { org, team in Self.snapshot(of: org, team) }
        source.hold(team: "web")
        let store = makeStore()
        let reading = Task { await store.refresh() }
        while !(source.isHoldingTeam && !store.teams.isEmpty) { await Task.yield() }
        let web = TeamScope(org: "acme", team: "web")
        let app = TeamScope(org: "acme", team: "app")
        #expect(store.hasAnswer && !store.hasAnswered, "the pile is drawn when a team has answered, and the read is not over")
        #expect(store.scope(web) == .reading && store.scopedItems(web).isEmpty, "web is being read: no request of app is drawn in its place")
        #expect(store.scopedSituation(web).mine == 0)
        #expect(store.scope(app) == .team(label: "Team app of acme") && store.scopedItems(app).allSatisfy { $0.team == "app" } && !store.scopedItems(app).isEmpty, "app answered: it is shown at once")
        #expect(store.scope(TeamScope(org: "acme", team: "nobody")) == .reading, "a team that is not listed is not said to be missing until every team has answered")
        source.releaseTeam()
        await reading.value
        #expect(store.scope(web) == .team(label: "Team web of acme") && store.scopedItems(web).allSatisfy { $0.team == "web" } && !store.scopedItems(web).isEmpty)
        #expect(store.scope(TeamScope(org: "acme", team: "nobody")) == .missing(id: "nobody"))
    }
}
