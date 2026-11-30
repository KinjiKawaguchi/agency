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
        selection.select(first.id)
        selection.keep(among: items)
        #expect(selection.itemID == first.id)
        selection.keep(among: Array(items.dropFirst()))
        #expect(selection.itemID == nil)
        selection.keep(among: items)
        #expect(selection.itemID == nil, "once let go of it does not come back by itself")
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
        let controller = InboxController(filter: .group("question"), query: InboxQuery(text: "plan", drafters: ["Lead"]), isFilterOpen: true)
        controller.clearAll()
        #expect(controller.filter == .all && !controller.query.isActive && controller.isFilterOpen, "the filters stay open: closing them is the owner's")
    }
}
