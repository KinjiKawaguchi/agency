#if canImport(SwiftUI)
import AgencyAPI
import AgencyModel
import SwiftUI

/// What a project's aim is read from: the org's definition, which holds the aims, and the chart, which holds the targets.
struct AimSource {
    let org: String
    let chart: OrgChartAnswer
    let store: ProjectAimsStore
    /// Whether the page is the unit of the project's own team, where that unit is "this unit".
    let isTeamsPage: Bool
}

/// The aim line of a project's properties (`AimProperty.tsx`): each KPI the team's plan names for the project with the target the team's own unit has for it. A read not answered yet is a bar
/// and one that failed says so with a way to read again, never "no aim".
struct ProjectAimRow: View {
    let project: UnitProject
    /// The name of the team that answers for the project, as the unit shows it.
    let teamName: String
    let source: AimSource

    var body: some View {
        VStack(alignment: .leading, spacing: 2) {
            Text(Ja.UnitTasks.Detail.aim).font(.caption).foregroundStyle(.secondary)
            value
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .task { await source.store.refresh(org: source.org) }
    }

    @ViewBuilder
    private var value: some View {
        switch source.store.body(of: source.org) {
        case .loading:
            Capsule().fill(Theme.card).frame(width: 120, height: 14).redacted(reason: .placeholder)
                .accessibilityElement(children: .ignore)
                .accessibilityLabel(Ja.Loading.loading)
        case .failed(let reason):
            VStack(alignment: .leading, spacing: 6) {
                Text(Ja.UnitTasks.Detail.aimUnread(reason)).font(.subheadline).foregroundStyle(Theme.danger).wrapping()
                Button(Ja.UnitTasks.Detail.readAgain) { Task { await source.store.reload(org: source.org) } }
                    .font(.subheadline)
                    .buttonStyle(.plain)
                    .foregroundStyle(Color.accentColor)
                    .frame(minHeight: 44, alignment: .leading)
            }
        case .answer(let definition):
            aims(ProjectAims.aims(of: project.epic.ticket.rawRef, team: project.team, definition: definition, chart: source.chart))
        }
    }

    @ViewBuilder
    private func aims(_ aims: [ProjectAims.Aim]) -> some View {
        if aims.isEmpty {
            Text(Ja.UnitTasks.Detail.noAim).font(.subheadline).wrapping()
        } else {
            VStack(alignment: .leading, spacing: 8) {
                ForEach(Array(aims.enumerated()), id: \.offset) { _, aim in line(aim) }
            }
        }
    }

    private func line(_ aim: ProjectAims.Aim) -> some View {
        VStack(alignment: .leading, spacing: 2) {
            switch aim.words {
            case .unknown:
                Text(aim.kpi).font(.subheadline.weight(.semibold)).wrapping()
            case .withoutTarget(let label):
                Text(label).font(.subheadline.weight(.semibold)).wrapping()
                Text(ProjectAims.noTarget(isTeamsPage: source.isTeamsPage, teamName: teamName)).font(.subheadline).foregroundStyle(.secondary).wrapping()
            case .target(let label, let line):
                Text(label).font(.subheadline.weight(.semibold)).wrapping()
                Text(line).font(.subheadline).wrapping()
            }
        }
        .accessibilityElement(children: .combine)
    }
}
#endif
