import AgencyAPI
import Foundation

/// The chart is one recursive view: a tap on an org, a department or unit, or a team roots it at that node, with the way back up as a breadcrumb.
/// The same rule holds in the chart of people and in the chart drawn from the org's definition.
extension OrgChartStore {
    /// Roots the chart at a node of an org: the org's when `focus` is `nil`. Another org is chosen first; an org the account does not have is ignored.
    public func go(to target: ChartTarget) {
        guard orgs.contains(where: { $0.id == target.org }) else { return }
        if isAll || org?.id != target.org { choose(target.org) }
        focus = target.focus
    }

    /// Follows a step of the breadcrumb.
    public func open(_ crumb: ChartCrumb) {
        go(to: crumb.target)
    }

    /// The way from the org down to the focus, as the chart in use can say it; empty when there is no focus, and `nil` when the chart cannot say it:
    /// it is not read yet, or the org does not have the node.
    var steps: [ChartStep]? {
        guard let focus else { return [] }
        if usesChart {
            guard case .ready(let chart)? = chartState else { return nil }
            return chart.steps(to: focus.id)
        }
        guard let tree, !tree.isMissing else { return nil }
        return tree.path
    }

    /// The focus was asked for, the chart in use has been read, and the org does not have the node: nothing is drawn but the way back.
    public var isFocusMissing: Bool {
        guard let focus else { return false }
        if usesChart {
            guard case .ready(let chart)? = chartState else { return false }
            return chart.unit(focus.id) == nil
        }
        return tree?.isMissing == true
    }

    /// The name of the node the chart is rooted at; `nil` for the org itself, and while it cannot be said.
    var focusLabel: String? { steps?.last?.label }

    /// Where the viewer is in the chart, from the top: the org, and each node down to the focus. Empty while the chart is rooted at the org, where the
    /// choice of org says it, and when every org is drawn.
    public var crumbs: [ChartCrumb] {
        guard focus != nil, !isAll, let org else { return [] }
        let way = steps ?? []
        let orgCrumb = ChartCrumb(label: org.label, target: ChartTarget(org: org.id), isHere: way.isEmpty)
        let down = way.enumerated().map { index, step in
            ChartCrumb(label: step.label, target: ChartTarget(org: org.id, focus: step.focus), isHere: index == way.count - 1)
        }
        return [orgCrumb] + down
    }
}
