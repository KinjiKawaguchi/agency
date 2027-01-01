import AgencyProtocol
@testable import AgencyAPI
@testable import AgencyModel
import Foundation
import Testing

/// The words of the region are the web's, and every sentence is made from what the node said and nothing else (agency#4288).
@Suite("The versions each node holds, as lines")
struct ConvergenceRowsTests {
    private let now = Timestamp.date(from: "2026-12-13T09:10:00Z")!

    private func answer(_ nodes: [ConvergenceNode], since: String? = "2026-12-13T09:00:00Z", newest: Int = 7) throws -> OrgConvergence {
        let json = #"{"org":"acme","newest":{"version":\#(newest)\#(since.map { #","since":"\#($0)""# } ?? "")},"nodes":[]}"#
        let base = try JSONDecoder().decode(OrgConvergence.self, from: Data(json.utf8))
        return OrgConvergence(org: base.org, newest: base.newest, nodes: nodes)
    }

    private func instant(_ text: String) throws -> Instant {
        try JSONDecoder().decode(Instant.self, from: Data("\"\(text)\"".utf8))
    }

    private func node(_ label: String, home: Bool = false, _ state: ConvergenceNode.State) -> ConvergenceNode {
        ConvergenceNode(origin: "https://\(label.lowercased()).example", label: label, isHome: home, state: state)
    }

    @Test("the newest version is said with since when it was held when the node said, and without it when not")
    func newest() throws {
        #expect(ConvergenceRows.lines(of: try answer([]), now: now).newest == "最新の変更は#7です（10 分前から）。")
        #expect(ConvergenceRows.lines(of: try answer([], since: nil), now: now).newest == "最新の変更は#7です。")
    }

    @Test("a node is at the newest or behind it, and says when it took the version only when it said so")
    func version() throws {
        let lines = ConvergenceRows.lines(of: try answer([
            node("Home", home: true, .read(version: 7, tookAt: try instant("2026-12-13T09:00:00Z"), isLate: false, teams: [])),
            node("Lab", .read(version: 6, tookAt: nil, isLate: false, teams: [])),
        ]), now: now)
        #expect(lines.nodes[0].version == "#7まで反映（最新）" && lines.nodes[0].tookAt == "10 分前に受け取りました")
        #expect(lines.nodes[1].version == "#6まで反映（最新は#7）" && lines.nodes[1].tookAt == nil)
        #expect(lines.nodes.map(\.label) == ["Home", "Lab"] && lines.nodes.map(\.isHome) == [true, false])
    }

    @Test("a node is late when the node says so, never by this app's own sum")
    func late() throws {
        let lines = ConvergenceRows.lines(of: try answer([
            node("A", .read(version: 6, tookAt: nil, isLate: true, teams: [])),
            node("B", .read(version: 1, tookAt: nil, isLate: false, teams: [])),
            node("C", .read(version: 7, tookAt: nil, isLate: true, teams: [])),
        ]), now: now)
        #expect(lines.nodes.map(\.isLate) == [true, false, true])
        #expect(lines.nodes[0].late == "10 分以上遅れています" && lines.nodes[1].late == nil)
    }

    @Test("a team is said by its state, and one this app does not know is not drawn")
    func teams() throws {
        let lines = ConvergenceRows.lines(of: try answer([node("Lab", .read(version: 7, tookAt: nil, isLate: false, teams: [
            TeamConvergence(team: "a", state: .running(applied: 7)), TeamConvergence(team: "b", state: .running(applied: nil)), TeamConvergence(team: "c", state: .notStarted),
            TeamConvergence(team: "d", state: .notConfigured), TeamConvergence(team: "e", state: .unknown),
        ]))]), now: now)
        #expect(lines.nodes[0].teams.map(\.team) == ["a", "b", "c", "d"])
        #expect(lines.nodes[0].teams.map(\.state) == [
            "動いています（#7まで反映済み）", "動いています（どの変更まで反映したかは、まだ返していません）", "動いていません: 起動しないか、応答しません", "このノードに置かれていますが、動かす設定がありません",
        ])
    }

    @Test("a node that could not be read says why in the web's words by code, and in the node's own for a code this app does not know", arguments: [
        (ReasonCode.couldNotReach, "このノードは、そのノードから答えを得られませんでした。"), (.refused, "そのノードがエラーを返しました。"),
        (.notServed, "そのノードは、どの変更まで反映したかを返しません。"), (.badAnswer, "そのノードが返した答えは、使えませんでした。"),
        (.notAsked, "このノードは、まだそのノードに問い合わせていません。"),
    ])
    func why(code: ReasonCode, words: String) throws {
        let lines = ConvergenceRows.lines(of: try answer([node("Gone", .unreachable(reason: "node sentence", code: code))]), now: now)
        #expect(lines.nodes[0].body == words && lines.nodes[0].version == nil && lines.nodes[0].teams.isEmpty)
        let unknown = ConvergenceRows.lines(of: try answer([node("Gone", .unreachable(reason: "a newer node's sentence", code: .unknown))]), now: now)
        #expect(unknown.nodes[0].body == "a newer node's sentence")
    }

    @Test("a node of an older release says the release and how to see its version")
    func notOffered() throws {
        let lines = ConvergenceRows.lines(of: try answer([node("Old", .notOffered(release: "0.4.1"))]), now: now)
        #expect(lines.nodes[0].body == "そのノードのリリース 0.4.1 は、どの変更まで反映したかを返しません。そのノードを更新すると表示されます。")
        #expect(lines.nodes[0].version == nil && !lines.nodes[0].isLate)
    }
}
