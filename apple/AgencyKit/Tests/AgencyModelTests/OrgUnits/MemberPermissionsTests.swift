@testable import AgencyAPI
@testable import AgencyModel
import Foundation
import Testing

@Suite("What a member may do")
struct MemberPermissionsTests {
    private func member(_ kind: ChartMember.Kind) -> ChartMember { ChartMember(id: "m", label: "M", kind: kind, unit: "app", team: "app") }

    private typealias W = Ja.UnitPerson.Permissions

    @Test("an agent decides nothing, signs nothing and reads its own team, in the web's order, whoever looks and wherever the root key is")
    func agent() {
        for (isViewer, isRootNode) in [(false, false), (true, true), (true, false), (false, true)] {
            let lines = MemberPermissions.of(member(.agent), isViewer: isViewer, isRootNode: isRootNode)
            #expect(lines.map(\.item) == [.decides, .signs, .reads])
            #expect(lines.map(\.words) == ["決める: なし", "署名: なし（鍵を持たない）", "読める: 自分のチーム"])
        }
    }

    @Test("a person decides the requests addressed to them, and no more: their role and what they read wait for the node to say it")
    func person() {
        for (isViewer, isRootNode) in [(false, false), (false, true), (true, false)] {
            let lines = MemberPermissions.of(member(.person), isViewer: isViewer, isRootNode: isRootNode)
            #expect(lines.map(\.item) == [.decides])
            #expect(lines.map(\.words) == ["決める: 自分宛てのリクエスト"])
        }
    }

    @Test("the org changes of the root key are added only on the viewer's own page, on the node that holds the root")
    func orgChanges() {
        let lines = MemberPermissions.of(member(.person), isViewer: true, isRootNode: true)
        #expect(lines.map(\.item) == [.decides, .orgChanges])
        #expect(lines.last?.words == "組織の変更: 組織の鍵（このノード）")
    }

    @Test("a member of a kind this app does not know has none said: it is neither a person who decides nor an agent that holds no key")
    func unknownKind() {
        #expect(MemberPermissions.of(member(.unknown), isViewer: true, isRootNode: true).isEmpty)
    }
}
