import AgencyAPI
import Foundation

/// The node an org's chart is rooted at, when it is not the org itself. In the chart of people a team is a unit, so a unit is every node below the
/// org; in the chart drawn from the org's definition a department and a team are told apart.
public enum ChartFocus: Equatable, Hashable, Sendable {
    case unit(String)
    case team(String)

    public var id: String {
        switch self {
        case .unit(let id), .team(let id): id
        }
    }
}

/// Where a tap on a node of the chart goes: an org, whole (`focus` is `nil`), or a node of it.
public struct ChartTarget: Equatable, Hashable, Sendable {
    public let org: String
    public let focus: ChartFocus?

    public init(org: String, focus: ChartFocus? = nil) {
        self.org = org
        self.focus = focus
    }
}

/// One step of the way from the top of the chart to where it is rooted. The last one is where the viewer is.
public struct ChartCrumb: Equatable, Sendable, Identifiable {
    public let label: String
    /// Where a tap on the step goes.
    public let target: ChartTarget
    public let isHere: Bool

    public init(label: String, target: ChartTarget, isHere: Bool) {
        self.label = label
        self.target = target
        self.isHere = isHere
    }

    public var id: String { "\(target.org)/\(target.focus.map { "\($0)" } ?? "")" }
}

/// A step of the way from an org down to the focus.
public struct ChartStep: Equatable, Sendable {
    public let focus: ChartFocus
    public let label: String

    public init(focus: ChartFocus, label: String) {
        self.focus = focus
        self.label = label
    }
}

extension OrgChartAnswer {
    /// The unit with this id, if the answer holds it.
    func unit(_ id: String) -> ChartUnit? { units.first { $0.id == id } }

    /// The units from the top down to `unit`, each as a step; `nil` when the answer does not hold it. A parent the answer does not hold ends the way.
    func steps(to unit: String) -> [ChartStep]? {
        guard var at = self.unit(unit) else { return nil }
        var way: [ChartStep] = []
        while way.count <= units.count {
            way.insert(ChartStep(focus: .unit(at.id), label: at.label), at: 0)
            guard let parent = at.parent.flatMap(self.unit) else { break }
            at = parent
        }
        return way
    }
}
