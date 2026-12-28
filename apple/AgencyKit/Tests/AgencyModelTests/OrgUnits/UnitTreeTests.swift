@testable import AgencyAPI
@testable import AgencyModel
import Foundation
import Testing

/// The tree of units as the web draws it (`web/src/pages/org-chart/model/unitModel.ts`): every level the same step, a deep branch slides left as it is read, the units
/// above the row being read stand on top, a few of them, and many children of one unit come a page at a time.
@Suite("The unit tree")
struct UnitTreeTests {
    private func unit(_ id: String, parent: String? = nil) -> ChartUnit {
        ChartUnit(id: id, label: id.uppercased(), parent: parent, holds: ChartHolds(people: 0, agents: 0))
    }

    /// A chain of `depth` units, each in the one before.
    private func chain(_ depth: Int) -> [ChartUnit] {
        (0..<depth).map { unit("u\($0)", parent: $0 == 0 ? nil : "u\($0 - 1)") }
    }

    private func rows(_ units: [ChartUnit], folded: Set<String> = [], limits: [String: Int] = [:]) -> [UnitRow] {
        UnitLayout.rows(of: UnitTree(units: units), folded: folded, limits: limits)
    }

    // MARK: The tree

    @Test("the children of a unit stay in the order the node gave, and a top unit is one with no parent")
    func shape() {
        let tree = UnitTree(units: [unit("a"), unit("b"), unit("a2", parent: "a"), unit("a1", parent: "a")])
        #expect(tree.roots == ["a", "b"])
        #expect(tree.childrenOf("a") == ["a2", "a1"], "the order of the definition, not the alphabet")
        #expect(tree.childrenOf("b").isEmpty)
    }

    @Test("a unit whose parent the chart does not have is a top unit, never hidden for want of a parent")
    func orphan() {
        let tree = UnitTree(units: [unit("a"), unit("lost", parent: "missing")])
        #expect(tree.roots == ["a", "lost"])
    }

    @Test("the way to a unit runs from the top one down to it, empty for a unit the chart does not have, and ends where a cycle returns")
    func path() {
        let tree = UnitTree(units: [unit("a"), unit("b", parent: "a"), unit("c", parent: "b")])
        #expect(tree.pathOf("c").map(\.id) == ["a", "b", "c"])
        #expect(tree.pathOf("a").map(\.id) == ["a"])
        #expect(tree.pathOf("zzz").isEmpty)
        let cycle = UnitTree(units: [unit("x", parent: "y"), unit("y", parent: "x")])
        #expect(Set(cycle.pathOf("x").map(\.id)) == ["x", "y"] && cycle.pathOf("x").count == 2)
    }

    // MARK: The rows

    @Test("a unit is followed by its children, a level further in, and each says whether it has children and is open")
    func levels() {
        let list = rows([unit("a"), unit("b", parent: "a"), unit("c", parent: "b"), unit("d")])
        #expect(list == [
            .unit(id: "a", depth: 0, hasChildren: true, isOpen: true), .unit(id: "b", depth: 1, hasChildren: true, isOpen: true),
            .unit(id: "c", depth: 2, hasChildren: false, isOpen: true), .unit(id: "d", depth: 0, hasChildren: false, isOpen: true),
        ])
    }

    @Test("a folded unit shows no children, and says it is closed")
    func folded() {
        let list = rows([unit("a"), unit("b", parent: "a"), unit("c")], folded: ["a"])
        #expect(list == [.unit(id: "a", depth: 0, hasChildren: true, isOpen: false), .unit(id: "c", depth: 0, hasChildren: false, isOpen: true)])
    }

    @Test("twenty children show at a time, then a row says how many are left, and asking adds twenty more")
    func pages() {
        let kids = (0..<45).map { unit("k\($0)", parent: "p") }
        let units = [unit("p")] + kids
        let first = rows(units)
        #expect(first.count == 1 + 20 + 1)
        #expect(first.last == .more(parent: "p", depth: 1, rest: 25))
        let second = rows(units, limits: ["p": 40])
        #expect(second.count == 1 + 40 + 1 && second.last == .more(parent: "p", depth: 1, rest: 5))
        let all = rows(units, limits: ["p": 60])
        #expect(all.count == 1 + 45, "no row of more once every child shows")
        #expect(rows([unit("p")] + (0..<20).map { unit("k\($0)", parent: "p") }).count == 21, "exactly a page needs no row of more")
    }

    @Test("a unit that is on no way down from a top unit is not drawn, and the tree still ends")
    func cycle() {
        let list = rows([unit("top"), unit("x", parent: "y"), unit("y", parent: "x")])
        #expect(list == [.unit(id: "top", depth: 0, hasChildren: false, isOpen: true)])
    }

    // MARK: Sliding and stacking

    @Test("the tree slides left one level less than the depth of the row being read")
    func shift() {
        #expect(UnitLayout.shift(depth: 0, indent: 16) == 0 && UnitLayout.shift(depth: 1, indent: 16) == 0)
        #expect(UnitLayout.shift(depth: 2, indent: 16) == 16 && UnitLayout.shift(depth: 10, indent: 16) == 144)
    }

    @Test("the last three units above the row stand on top, and the ones above them are only counted")
    func stack() {
        let path = chain(7)
        #expect(UnitLayout.stack(of: Array(path.prefix(0))).hidden == 0)
        let few = UnitLayout.stack(of: Array(path.prefix(3)))
        #expect(few.hidden == 0 && few.shown.map(\.id) == ["u0", "u1", "u2"] && few.hiddenUpTo == nil)
        let many = UnitLayout.stack(of: path)
        #expect(many.hidden == 4 && many.shown.map(\.id) == ["u4", "u5", "u6"])
        #expect(many.hiddenUpTo?.id == "u3", "the row that says how many are hidden takes the reader to the last of them")
        #expect(UnitLayout.stack(of: Array(path.prefix(4))).hidden == 1)
    }

    @Test("the row being read is the first that has not scrolled out under the stack of its own ancestors")
    func firstVisible() {
        // Ten rows of 20 points, the list scrolled by 55: rows 0 and 1 are above the top (their bottoms are 20 and 40, less than 55), row 2 ends at 60 − 55 = 5.
        let bottoms = (0..<10).map { Double(($0 + 1) * 20 - 55) }
        var asked = Set<Int>()
        let bottomOf: (Int) -> Double = { asked.insert($0); return bottoms[$0] }
        #expect(UnitLayout.firstVisible(count: 10, bottomOf: bottomOf, edgeOf: { _ in 0 }) == 2)
        #expect(asked.count < 10, "a binary search does not measure every row")
        // A stack 12 points tall hides row 2 (its bottom, 5, is under it): the first with room below the stack is row 3.
        #expect(UnitLayout.firstVisible(count: 10, bottomOf: { bottoms[$0] }, edgeOf: { _ in 12 }) == 3)
        #expect(UnitLayout.firstVisible(count: 10, bottomOf: { _ in -1 }, edgeOf: { _ in 0 }) == nil, "every row is above the top")
        #expect(UnitLayout.firstVisible(count: 0, bottomOf: { _ in 1 }, edgeOf: { _ in 0 }) == nil)
    }

    // MARK: Scale

    @Test("an org 100 levels deep and one unit with 300 children stay small and fast")
    func scale() {
        let clock = ContinuousClock()
        let deep = chain(100)
        let wide = [unit("p")] + (0..<300).map { unit("k\($0)", parent: "p") }
        var deepRows: [UnitRow] = []
        var wideRows: [UnitRow] = []
        var path: [ChartUnit] = []
        let took = clock.measure {
            let tree = UnitTree(units: deep)
            deepRows = UnitLayout.rows(of: tree, folded: [], limits: [:])
            path = tree.pathOf("u99")
            wideRows = rows(wide)
        }
        #expect(deepRows.count == 100 && deepRows.last?.depth == 99)
        #expect(path.count == 100 && UnitLayout.stack(of: path).hidden == 97)
        #expect(wideRows.count == 1 + 20 + 1, "300 children draw 20 rows and one that says 280 are left")
        #expect(wideRows.last == .more(parent: "p", depth: 1, rest: 280))
        #expect(took < .seconds(1))
    }
}
