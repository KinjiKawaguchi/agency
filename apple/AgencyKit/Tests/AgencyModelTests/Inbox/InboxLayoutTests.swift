import AgencyAPI
@testable import AgencyModel
import Foundation
import Testing

@MainActor
@Suite("The inbox's layout by width")
struct InboxLayoutTests {
    @Test("below 720 points it is one column, from 720 a list beside the request, from 1,400 three columns")
    func thresholds() {
        #expect(InboxLayout(width: 320) == .phone && InboxLayout(width: 390) == .phone && InboxLayout(width: 719.5) == .phone)
        #expect(InboxLayout(width: 720) == .wide && InboxLayout(width: 1000) == .wide && InboxLayout(width: 1399.5) == .wide)
        #expect(InboxLayout(width: 1400) == .veryWide && InboxLayout(width: 2000) == .veryWide)
    }

    @Test("the sizes of the iPad, in portrait and landscape and in Split View, follow the width: a third or two thirds of a screen is a phone's layout")
    func ipad() {
        // iPad mini and iPad 11-inch in portrait, iPad 11-inch and 13-inch in landscape.
        #expect([744, 820, 834, 1024, 1180, 1194, 1366].map { InboxLayout(width: CGFloat($0)) } == Array(repeating: .wide, count: 7))
        // Split View: a third, and two thirds of an iPad 11-inch in portrait; a third of one in landscape.
        #expect([320, 375, 507, 639].map { InboxLayout(width: CGFloat($0)) } == Array(repeating: .phone, count: 4))
        #expect(InboxLayout(width: 834 / 2) == .phone && InboxLayout(width: 1194 / 3) == .phone)
    }

    @Test("a window whose size class is compact is one column, whatever its width says")
    func compact() {
        #expect(InboxLayout(width: 1000, isCompact: true) == .phone && InboxLayout(width: 1500, isCompact: true) == .phone)
        #expect(InboxLayout(width: 1000, isCompact: false) == .wide)
    }

    @Test("only the split layouts have a list column, and only the widest has a column for the box to decide")
    func columns() {
        #expect(InboxLayout.phone.listColumnWidth == nil && !InboxLayout.phone.isSplit && !InboxLayout.phone.hasBoxColumn)
        #expect(InboxLayout.wide.listColumnWidth == 340 && InboxLayout.wide.isSplit && !InboxLayout.wide.hasBoxColumn)
        #expect(InboxLayout.veryWide.listColumnWidth == 360 && InboxLayout.veryWide.isSplit && InboxLayout.veryWide.hasBoxColumn)
        #expect(InboxLayout.boxWidth == 390)
    }

    @Test("what is open stays while it is in the inbox, and is let go of when it is decided or leaves")
    func selection() throws {
        let items = Desk.openItems([Teams.team()])
        let first = try #require(items.first)
        var selection = InboxSelection()
        selection.select(first.id, among: items)
        selection.keep(among: items, isReadEnded: true)
        #expect(selection.itemID == first.id)
        selection.keep(among: Array(items.dropFirst()), isReadEnded: false)
        #expect(selection.itemID == nil, "it was in the inbox and is not: let go of at once, whether or not a read is under way")
        selection.keep(among: items, isReadEnded: true)
        #expect(selection.itemID == nil, "once let go of it does not come back by itself")
    }

    @Test("a request that was in the inbox when it was opened is let go of at once when it leaves, and one that was not waits for the read to end")
    func selectionWaitsOnlyForARequestNotListedYet() throws {
        let items = Desk.openItems([Teams.team()])
        let first = try #require(items.first)
        let without = Array(items.dropFirst())

        var listed = InboxSelection()
        listed.select(first.id, among: items)
        listed.keep(among: without, isReadEnded: false)
        #expect(listed.itemID == nil, "it was in the inbox when opened")

        var notListed = InboxSelection()
        notListed.select(first.id, among: without)
        #expect(notListed.isAbsent(from: without) && !notListed.isAbsent(from: items))
        notListed.keep(among: without, isReadEnded: false)
        #expect(notListed.itemID == first.id, "a read is under way: the team that has it may not have answered")
        notListed.keep(among: without, isReadEnded: true)
        #expect(notListed.itemID == nil, "the read ended without it")

        var arrived = InboxSelection()
        arrived.select(first.id, among: without)
        arrived.keep(among: items, isReadEnded: false)
        arrived.keep(among: without, isReadEnded: false)
        #expect(arrived.itemID == nil, "once a read has shown it, it is in the inbox like any other: when it leaves it is let go of at once")

        var tapped = InboxSelection()
        tapped.follow(stack: [first.id], in: .phone)
        tapped.keep(among: without, isReadEnded: false)
        #expect(tapped.itemID == nil, "a request opened from a card of the list was in the inbox")
    }

    @Test("one column pushes the open request and a split layout does not, from one value")
    func stack() throws {
        let first = try #require(Desk.openItems([Teams.team()]).first)
        let selection = InboxSelection(itemID: first.id)
        #expect(selection.stack(in: .phone) == [first.id])
        #expect(selection.stack(in: .wide).isEmpty && selection.stack(in: .veryWide).isEmpty, "beside the list, nothing is pushed over it")
        #expect(InboxSelection().stack(in: .phone).isEmpty)
    }

    @Test("a change of width keeps the open request, because the stack is derived from it")
    func widthChange() throws {
        let first = try #require(Desk.openItems([Teams.team()]).first)
        var selection = InboxSelection()
        selection.follow(stack: [first.id], in: .phone)
        #expect(selection.itemID == first.id && selection.stack(in: .wide).isEmpty, "phone to wide: it is beside the list")
        #expect(selection.stack(in: .phone) == [first.id], "and wide to phone: it is pushed again")
        var wide = InboxSelection(itemID: first.id)
        wide.follow(stack: [], in: .wide)
        #expect(wide.itemID == first.id, "a stack that a split layout reports empty is not a request closed")
    }

    @Test("the back button of one column closes the request, and a link opens one")
    func backAndLink() throws {
        let first = try #require(Desk.openItems([Teams.team()]).first)
        var selection = InboxSelection(itemID: first.id)
        selection.follow(stack: [], in: .phone)
        #expect(selection.itemID == nil)
        selection.follow(stack: [first.id], in: .phone)
        #expect(selection.itemID == first.id)
    }

    @Test("clearing takes off the kind and every condition together")
    func clearAll() {
        let controller = InboxController(filter: .group("request"), query: InboxQuery(text: "plan", drafters: ["Lead"]), isFilterOpen: true)
        controller.clearAll()
        #expect(controller.filter == .all && !controller.query.isActive && controller.isFilterOpen, "the filters stay open: closing them is the owner's")
    }

    @Test("a named request the inbox does not hold is said to be missing, until another request is opened")
    func namedAndMissing() throws {
        let items = Desk.openItems([Teams.team()])
        let first = try #require(items.first)
        var selection = InboxSelection()
        selection.name("gone", among: items)
        #expect(selection.itemID == "gone" && selection.missingWords(isUnread: false) == nil)
        // The stack hands back what it holds: the request is still the named one.
        selection.follow(stack: ["gone"], in: .phone)
        selection.keep(among: items, isReadEnded: true)
        #expect(selection.itemID == nil && selection.missingID == "gone")
        #expect(selection.missingWords(isUnread: false) == Ja.Inbox.missing)
        #expect(selection.missingWords(isUnread: true) == Ja.Inbox.missingUnread)
        selection.follow(stack: [], in: .phone)
        selection.keep(among: items, isReadEnded: true)
        #expect(selection.missingID == "gone", "an empty stack, and a read that does not hold it, say nothing new")
        selection.follow(stack: [first.id], in: .phone)
        #expect(selection.missingID == nil)
    }

    @Test("what was said of a named request ends once the inbox holds it")
    func missingEndsWhenListed() throws {
        let items = Desk.openItems([Teams.team()])
        let first = try #require(items.first)
        var selection = InboxSelection()
        selection.name(first.id, among: [])
        selection.keep(among: [], isReadEnded: true)
        #expect(selection.missingID == first.id)
        selection.keep(among: items, isReadEnded: true)
        #expect(selection.missingID == nil)
    }

    @Test("another request picked after a named one says nothing when it leaves the inbox")
    func pickedAfterNamedSaysNothing() throws {
        let items = Desk.openItems([Teams.team()])
        let first = try #require(items.first)
        var selection = InboxSelection()
        selection.name("gone", among: items)
        selection.follow(stack: [first.id], in: .phone)
        selection.keep(among: [], isReadEnded: true)
        #expect(selection.itemID == nil && selection.missingID == nil)
    }

    @Test("after a decision a phone goes back to the list, and a split layout opens the next request")
    func afterDeciding() {
        for layout in [InboxLayout.wide, .veryWide] {
            #expect(InboxSelection.opens(afterDeciding: "next", in: layout) == "next")
            #expect(InboxSelection.opens(afterDeciding: nil, in: layout) == nil)
        }
        #expect(InboxSelection.opens(afterDeciding: "next", in: .phone) == nil, "the next request would replace the one decided with nothing to say it was kept")
        #expect(InboxSelection.opens(afterDeciding: nil, in: .phone) == nil)
    }
}
