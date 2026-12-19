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

    @Test("every request of the owner's is one group, a proposal, a question and a board request alike, and others' last")
    func groups() {
        let list = InboxList(items: items())
        #expect(list.sections.map(\.key) == [.group("request"), .others])
        #expect(list.sections.map(\.count) == [3, 1])
        #expect(list.sections.map(\.heading) == ["返信が必要", "ほかのメンバーの返信待ち"])
        #expect(InboxKind.allCases == [.request, .sign])
        for group in [DeskGroup.proposal, .pendingDecision, .question, .unrecognized] { #expect(InboxKind(group) == .request, "\(group)") }
        #expect(InboxKind(.others) == nil)
    }

    @Test("the requests in the order they are drawn leave out those of a folded group, and a search opens it again")
    func shownItemIDs() {
        let list = InboxList(items: items())
        let all = list.sections.flatMap { $0.items.map(\.id) }
        #expect(list.shownItemIDs(folds: InboxFolds()) == all)
        var folds = InboxFolds()
        folds.toggle(.group("question"))
        let question = list.sections.first { $0.key == .group("question") }?.items.map(\.id) ?? []
        #expect(!question.isEmpty)
        #expect(list.shownItemIDs(folds: folds) == all.filter { !question.contains($0) })
        let searching = InboxList(items: items(), query: InboxQuery(text: "a"))
        #expect(searching.shownItemIDs(folds: folds) == searching.sections.flatMap { $0.items.map(\.id) })
    }

    @Test("the line under the conditions says of how many in all only when the total is known, and says nothing of a total when a team could not be read")
    func appliedLine() {
        let narrowed = InboxList(items: items(), query: InboxQuery(text: "zzzz no such words"))
        let all = InboxList(items: items())
        let counted = all.matchCount
        #expect(counted > 0 && all.totalCount == counted)
        #expect(all.appliedLine(isTotalKnown: true) == Ja.Inbox.matches(counted, of: all.totalCount))
        #expect(all.appliedLine(isTotalKnown: false) == Ja.Inbox.matching(counted))
        #expect(!all.appliedLine(isTotalKnown: false).contains("全"), "no total is claimed while it is not known")
        for isTotalKnown in [true, false] {
            #expect(narrowed.matchCount == 0 && narrowed.appliedLine(isTotalKnown: isTotalKnown) == Ja.Inbox.noMatches, "none match: the same line whether or not the total is known")
        }
    }

    @Test("one kind chosen shows only that group, and not the requests of others")
    func oneKind() {
        let list = InboxList(items: items(), filter: .group("request"))
        #expect(list.sections.map(\.key) == [.group("request")])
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

    @Test("the kinds can be put under other headings by one setting: the requests and the changes to sign under one")
    func joined() {
        let joined = InboxKindGroup(kinds: [.request, .sign], heading: "待っているもの")
        let list = InboxList(items: items(), groups: [joined])
        #expect(list.sections.map(\.heading) == ["待っているもの", "ほかのメンバーの返信待ち"])
        #expect(list.sections.first?.count == 3)
        #expect(InboxList(items: items(), filter: .group(joined.id), groups: [joined]).sections.count == 1)
    }

    @Test("below the groups: the decisions made lately are shown with every kind only, and with nothing shown at all the inbox says there is nothing")
    func presentation() {
        let some = InboxList(items: items())
        let empty = InboxList(items: [])
        let emptyKind = InboxList(items: [], filter: .group("request"))
        // Nothing chosen, nothing to show: the empty state; decisions made lately, or why they could not be read, are a group of their own and no empty state.
        #expect(empty.presentation(decidedCount: 0, hasFailedDecision: false, hasDecidedFailure: false) == .init(showsDecided: false, isNothing: true))
        #expect(empty.presentation(decidedCount: 2, hasFailedDecision: false, hasDecidedFailure: false) == .init(showsDecided: true, isNothing: false))
        #expect(empty.presentation(decidedCount: 0, hasFailedDecision: false, hasDecidedFailure: true) == .init(showsDecided: true, isNothing: false))
        // A kind chosen takes the decisions made lately and their failure off, so a kind with nothing says so, whatever the decisions are.
        #expect(emptyKind.presentation(decidedCount: 0, hasFailedDecision: false, hasDecidedFailure: false) == .init(showsDecided: false, isNothing: true))
        #expect(emptyKind.presentation(decidedCount: 3, hasFailedDecision: false, hasDecidedFailure: true) == .init(showsDecided: false, isNothing: true))
        // Requests are shown: never the empty state.
        #expect(some.presentation(decidedCount: 0, hasFailedDecision: false, hasDecidedFailure: true) == .init(showsDecided: true, isNothing: false))
        #expect(InboxList(items: items(), filter: .group("request")).presentation(decidedCount: 1, hasFailedDecision: false, hasDecidedFailure: false) == .init(showsDecided: false, isNothing: false))
    }

    @Test("a group folded stays folded until it is opened again, and is still counted")
    func folds() {
        var folds = InboxFolds()
        folds.toggle(.others)
        #expect(folds.isFolded(.others) && !folds.isFolded(.group("request")))
        folds.toggle(.others)
        #expect(!folds.isFolded(.others))
    }

    @Test("a group folded opens while the owner searches, and folds again when the search is gone")
    func foldsOpenWhileSearching() {
        var folds = InboxFolds()
        folds.toggle(.group("request"))
        #expect(folds.isFolded(.group("request")) && !folds.isFolded(.group("request"), isSearching: true))
        #expect(folds.isFolded(.group("request"), isSearching: false))
    }
}
