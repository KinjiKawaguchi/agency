import AgencyAPI
import Foundation

/// The units above a unit, nearest last, as the crumbs of its page: `… › parent › unit`. The page is of a unit that is itself the last level, and at most five levels are drawn
/// in all, so a deep tree shows the four nearest ancestors and says how many are left out above them.
public struct UnitCrumbs: Equatable, Sendable {
    /// The most levels drawn, the unit's own included.
    public static let levels = 5

    /// The ancestors that are drawn, from the highest to the unit's parent.
    public let shown: [ChartUnit]
    /// How many ancestors above `shown` are left out.
    public let hidden: Int

    /// - Parameter path: the units from the top one down to the unit itself, as `UnitTree.pathOf` gives it.
    public init(path: [ChartUnit]) {
        let ancestors = Array(path.dropLast())
        let room = Self.levels - 1
        shown = Array(ancestors.suffix(room))
        hidden = max(0, ancestors.count - room)
    }

    public var isEmpty: Bool { shown.isEmpty }
}
