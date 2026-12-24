import AgencyAPI
import Foundation

/// A row of the list: a unit, a person or an agent under it, a seat no one has taken, or the button that shows more of the children of one.
public enum UnitRow: Equatable, Sendable, Identifiable {
    case unit(id: String, depth: Int, hasChildren: Bool, isOpen: Bool)
    case member(UnitMember, depth: Int)
    case seat(ChartSeat, depth: Int)
    case more(parent: String, depth: Int, rest: Int)

    public var id: String {
        switch self {
        case .unit(let id, _, _, _): "unit:\(id)"
        case .member(let member, _): "member:\(member.id)"
        case .seat(let seat, _): "seat:\(seat.id)"
        case .more(let parent, _, _): "more:\(parent)"
        }
    }

    public var depth: Int {
        switch self {
        case .unit(_, let depth, _, _), .member(_, let depth), .seat(_, let depth), .more(_, let depth, _): depth
        }
    }

    /// The unit the row is of: its own, the one a member or a seat is under (`UnitMembers.orgPlace` for the org itself), or the one whose children it shows more of.
    public var unit: String {
        switch self {
        case .unit(let id, _, _, _): id
        case .member(let member, _): member.place
        case .seat(let seat, _): UnitSeats.place(of: seat)
        case .more(let parent, _, _): parent
        }
    }

    /// Whether the way down to the row includes its unit: a member or a seat is under its unit and a "show more" row stands in its parent, while a unit's own row stacks only
    /// what is above it.
    public var isOnItsUnitsWay: Bool {
        if case .unit = self { return false }
        return true
    }
}

/// How the tree of units is laid out: what is open, how many children each unit shows, which row is read, and what stands above it.
public enum UnitLayout {
    /// How many children of a unit show before "show more", and how many each "show more" adds.
    public static let page = 20
    /// How many of the units above the row being read stay on top of the list; the ones above them are only counted.
    public static let stacked = 3
    /// From this level on, a row says its level, since the steps no longer say it (the tree slides left as it is read).
    public static let saysLevelFrom = 4

    /// The rows of the whole tree, as deep as the org is: the members and seats of the org itself, then each top unit; a unit, then its members (the head first), its seats and
    /// its children if it is open. Of many children the first `limit` show (`page` by default, more once asked for), then a row that says how many are left. A unit that is on no
    /// way down from a top unit (a cycle) is not drawn.
    /// - Parameters:
    ///   - members: the people and agents of a place, the unit's id or `UnitMembers.orgPlace`; none by default.
    ///   - seats: the seats of a place; none by default.
    public static func rows(
        of tree: UnitTree, folded: Set<String>, limits: [String: Int], members: (String) -> [UnitMember] = { _ in [] }, seats: (String) -> [ChartSeat] = { _ in [] }
    ) -> [UnitRow] {
        var rows: [UnitRow] = []
        func walk(_ id: String, depth: Int, way: Set<String>) {
            if way.contains(id) { return }
            let kids = tree.childrenOf(id)
            let people = members(id)
            let vacant = seats(id)
            let isOpen = !folded.contains(id)
            rows.append(.unit(id: id, depth: depth, hasChildren: !kids.isEmpty || !people.isEmpty || !vacant.isEmpty, isOpen: isOpen))
            guard isOpen else { return }
            for member in people { rows.append(.member(member, depth: depth + 1)) }
            for seat in vacant { rows.append(.seat(seat, depth: depth + 1)) }
            let limit = limits[id] ?? page
            let next = way.union([id])
            for kid in kids.prefix(limit) { walk(kid, depth: depth + 1, way: next) }
            if kids.count > limit { rows.append(.more(parent: id, depth: depth + 1, rest: kids.count - limit)) }
        }
        for member in members(UnitMembers.orgPlace) { rows.append(.member(member, depth: 0)) }
        for seat in seats(UnitMembers.orgPlace) { rows.append(.seat(seat, depth: 0)) }
        for root in tree.roots { walk(root, depth: 0, way: []) }
        return rows
    }

    /// How far the tree slides left when the row being read is at this depth, so that it stays near the left edge: one level less than its depth.
    public static func shift(depth: Int, indent: Double) -> Double { Double(max(0, depth - 1)) * indent }

    /// What stands on top of the list for the row being read: its ancestors, the last `stacked` of them, and how many above those are not shown.
    public static func stack(of path: [ChartUnit]) -> (hidden: Int, shown: [ChartUnit], hiddenUpTo: ChartUnit?) {
        let hidden = max(0, path.count - stacked)
        return (hidden, Array(path.dropFirst(hidden)), hidden > 0 ? path[hidden - 1] : nil)
    }

    /// The first of `count` rows that has not scrolled out under the stack, which is of its own ancestors and so as tall as `stack(of:)` says: its index, or
    /// `nil` when every row has. `bottomOf` is asked only for the rows that are probed, since measuring a row costs a layout.
    public static func firstVisible(count: Int, bottomOf: (Int) -> Double, edgeOf: (Int) -> Double) -> Int? {
        // The rows are in order down the page, so their bottoms rise: a binary search finds the first with any room below the top...
        var low = 0
        var high = count
        while low < high {
            let middle = (low + high) / 2
            if bottomOf(middle) > 0 { high = middle } else { low = middle + 1 }
        }
        // ...and from there the first that is clear of its own stack, which is within a few rows, since a stack is a few lines tall.
        for index in low..<max(low, count) where bottomOf(index) > edgeOf(index) { return index }
        return nil
    }
}
