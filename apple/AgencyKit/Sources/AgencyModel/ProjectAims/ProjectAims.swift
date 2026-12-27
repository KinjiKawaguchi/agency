import AgencyAPI
import Foundation

/// What a project aims at (`web/src/pages/org-chart/ui/tabs/tasks/projectAim.ts`): each KPI the team's plan names for it, with the target the team's own unit has for that KPI. The aims are in the org's
/// definition and the targets are the chart's.
public enum ProjectAims {
    /// One aim of a project, said.
    public struct Aim: Equatable, Sendable {
        /// What an aim says of its KPI.
        public enum Words: Equatable, Sendable {
            /// A KPI neither read lists: named by its id, with no target, which cannot be said without the KPI's unit.
            case unknown
            /// The KPI by its label, and the team's own unit has no target for it.
            case withoutTarget(label: String)
            /// The KPI by its label and the target in the words of the goal tab.
            case target(label: String, line: String)
        }

        /// The KPI's id, as the aim names it.
        public let kpi: String
        public let words: Words
    }

    /// The aims of the project `epic` of `team`, in the order of the team's plan: those of `teams[].plan.aims[]` whose epic is `epic`, the reference compared whole. Each is linked to the target
    /// the team's own unit (the unit whose id is the team's) has for the aim's KPI, by ids only: a unit above's target is never the project's.
    public static func aims(of epic: String, team: String, definition: OrgDefinition, chart: OrgChartAnswer) -> [Aim] {
        let aimed = definition.teams.first { $0.id == team }?.plan?.aims ?? [] // stand-in-ok(optional): a plan that states no aim leaves the field out
        let targets = chart.units.first { $0.id == team }?.targets ?? [] // stand-in-ok(optional): a unit with no target leaves the field out
        return aimed.filter { $0.epic == epic }.map { aim in
            // The chart lists only the KPIs a target names, in the version its targets were set in: where both list a KPI it is the chart's, so that a target is said in the unit it was set in.
            guard let kpi = chart.kpis?.first(where: { $0.id == aim.kpi }) ?? definition.kpis?.first(where: { $0.id == aim.kpi }) else {
                return Aim(kpi: aim.kpi, words: .unknown)
            }
            guard let target = targets.first(where: { $0.kpi == aim.kpi }) else { return Aim(kpi: aim.kpi, words: .withoutTarget(label: kpi.label)) }
            return Aim(kpi: aim.kpi, words: .target(label: kpi.label, line: UnitGoals.targetLine(target, of: kpi)))
        }
    }

    /// What is said where the team's own unit has no target for the KPI: "this unit" where the page is that unit's, its name where it is a unit above's.
    public static func noTarget(isTeamsPage: Bool, teamName: String) -> String { isTeamsPage ? Ja.UnitGoal.noTarget : Ja.UnitTasks.Detail.noTargetOf(teamName) }
}
