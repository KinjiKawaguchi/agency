import AgencyAPI
@testable import AgencyModel
import Foundation
import Testing

@Suite("The inbox's groups")
struct InboxListTests {
    /// A proposal, a question and a request of the board, all the owner's, and a proposal that is addressed to someone else.
    private func items() -> [DeskItem] {
        Desk.openItems([Teams.team(addRequests: [Teams.request(to: "frontend")])])
    }

    @Test("requests are grouped by kind in a fixed order, a board request and an unknown one among the decisions, and others' last")
    func groups() {
        let list = InboxList(items: items())
        #expect(list.sections.map(\.key) == [.group("decision"), .group("question"), .others])
        #expect(list.sections.map(\.count) == [2, 1, 1])
        #expect(list.sections.map(\.heading) == ["判断が必要", "質問", "ほかのメンバーの返信待ち"])
    }

    @Test("one kind chosen shows only that group, and not the requests of others")
    func oneKind() {
        let list = InboxList(items: items(), filter: .group("question"))
        #expect(list.sections.map(\.key) == [.group("question")])
        #expect(list.isNarrowed && !list.isEmpty)
    }

    @Test("a kind with nothing in it is empty because of the choice, and an inbox with nothing is empty without one")
    func empty() {
        let none = InboxList(items: items(), filter: .group("sign"))
        #expect(none.isEmpty && none.isNarrowed)
        let nothing = InboxList(items: [])
        #expect(nothing.isEmpty && !nothing.isNarrowed)
    }

    @Test("the changes to sign are a group of their own, and are counted with it")
    func signatures() {
        let change = RootChangeNotice.Item(id: "c1", what: "add member carol", org: "acme", orgID: "acme", receivedAt: nil)
        let list = InboxList(items: [], signatures: [change])
        #expect(list.sections.map(\.key) == [.group("sign")])
        #expect(list.sections.first?.count == 1 && list.sections.first?.signatures == [change])
    }

    @Test("the kinds can be put under other headings by one setting: a question and a decision under one")
    func joined() {
        let joined = InboxKindGroup(kinds: [.decision, .question], heading: "返事が必要")
        let list = InboxList(items: items(), groups: [joined, InboxKindGroup(kinds: [.sign], heading: "署名が必要")])
        #expect(list.sections.map(\.heading) == ["返事が必要", "ほかのメンバーの返信待ち"])
        #expect(list.sections.first?.count == 3)
        #expect(InboxList(items: items(), filter: .group(joined.id), groups: [joined]).sections.count == 1)
    }

    @Test("a group folded stays folded until it is opened again, and is still counted")
    func folds() {
        var folds = InboxFolds()
        folds.toggle(.others)
        #expect(folds.isFolded(.others) && !folds.isFolded(.group("decision")))
        folds.toggle(.others)
        #expect(!folds.isFolded(.others))
    }

    @Test("a group folded opens while the owner searches, and folds again when the search is gone")
    func foldsOpenWhileSearching() {
        var folds = InboxFolds()
        folds.toggle(.group("decision"))
        #expect(folds.isFolded(.group("decision")) && !folds.isFolded(.group("decision"), isSearching: true))
        #expect(folds.isFolded(.group("decision"), isSearching: false))
    }
}
