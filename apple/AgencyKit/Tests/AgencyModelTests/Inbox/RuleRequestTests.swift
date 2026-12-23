import AgencyAPI
import Foundation
import Testing
@testable import AgencyModel

@Suite("The request the node files for a broken rule")
struct RuleRequestTests {
    private static let id = "r-rule-1"
    private static let title = "A rule of \"Dependency watch\" is broken in app"

    /// A request from the reserved author `rules`, as a team's runtime lists it.
    private func rulesRequest(title: String = RuleRequestTests.title) -> [String: Any] {
        var request = Teams.request(id: Self.id, to: "owner", title: title, options: false, createdAt: "2026-12-20T09:10:00Z")
        request["from"] = "rules"
        return request
    }

    private func item(ruleRequests: [String]?, title: String = RuleRequestTests.title) -> DeskItem {
        Desk.openItems([Teams.team(addRequests: [rulesRequest(title: title)], ruleRequests: ruleRequests)]).first { $0.request.id == Self.id }!
    }

    @Test("it is the node's own only when the node's record lists it: an author called rules is not enough, and a node that sends no record has none")
    func byTheRecordOnly() {
        #expect(item(ruleRequests: [Self.id]).ruleRequest != nil)
        #expect(item(ruleRequests: []).ruleRequest == nil, "a request from `rules` that the node did not record is any other request")
        #expect(item(ruleRequests: nil).ruleRequest == nil)
        #expect(item(ruleRequests: ["another"]).ruleRequest == nil)
        #expect(item(ruleRequests: []).drafterName == "rules", "its author is drawn as it is for any request")
        #expect(item(ruleRequests: []).title == Self.title, "and its title is the node's own")
    }

    @Test("its title is a sentence with the unit and the plugin, its author the node, and its line says since when")
    func words() {
        let rule = item(ruleRequests: [Self.id])
        #expect(rule.title == "app が「Dependency watch」の決まりを守れていません")
        #expect(rule.drafterName == "決まり（ノード）")
        #expect(InboxCardWords.line(of: rule).hasPrefix("決まり（ノード） · "))
        #expect(InboxCardWords.line(of: rule).hasSuffix(" から"))
        #expect(rule.request.title == Self.title, "the node's own title is kept, for what is sent back")
    }

    @Test("a title that is not in the node's form is shown as the node wrote it, and still marked")
    func otherTitle() {
        let rule = item(ruleRequests: [Self.id], title: "Check the rules")
        #expect(rule.ruleRequest != nil)
        #expect(rule.ruleRequest?.names == nil)
        #expect(rule.title == "Check the rules")
    }

    @Test("the plugin may hold a quote and the unit is what follows the last marker; markers that overlap or name nothing read as no title")
    func names() {
        #expect(RuleRequest.names(in: "A rule of \"The \"best\" one\" is broken in app") == .init(plugin: "The \"best\" one", unit: "app"))
        #expect(RuleRequest.names(in: "A rule of \"a\" is broken in b\" is broken in c") == .init(plugin: "a\" is broken in b", unit: "c"))
        #expect(RuleRequest.names(in: "A rule of \" is broken in x") == nil, "the markers overlap")
        #expect(RuleRequest.names(in: "A rule of \"\" is broken in app") == nil, "no plugin")
        #expect(RuleRequest.names(in: "A rule of \"p\" is broken in ") == nil, "no unit")
        #expect(RuleRequest.names(in: "The rule of \"p\" is broken in app") == nil)
        #expect(RuleRequest.names(in: "") == nil)
    }

    @Test("a copy of the snapshot that names the view or its reader keeps the node's record")
    func copiesKeepTheRecord() {
        let snapshot = Teams.snapshot(addRequests: [rulesRequest()], ruleRequests: [Self.id])
        #expect(snapshot.labeled("Unit").ruleRequests == [Self.id])
        #expect(snapshot.read(by: "bob").ruleRequests == [Self.id])
        #expect(Team(snapshot: snapshot.labeled("Unit")).ruleRequests == [Self.id])
        #expect(Teams.snapshot().ruleRequests == nil)
    }

    @Test("it is marked since when it was filed")
    func since() {
        let rule = item(ruleRequests: [Self.id])
        #expect(rule.ruleRequest?.since == rule.request.createdAt)
    }
}
