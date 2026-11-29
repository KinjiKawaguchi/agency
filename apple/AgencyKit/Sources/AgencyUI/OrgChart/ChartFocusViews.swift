#if canImport(SwiftUI)
import AgencyModel
import SwiftUI

/// Where the viewer is in the chart, from the top, each step a way back up; the last is where they are.
struct ChartCrumbsView: View {
    let crumbs: [ChartCrumb]
    var onOpen: ((ChartCrumb) -> Void)?

    var body: some View {
        FlowLine(spacing: 6) {
            ForEach(crumbs) { crumb in
                Button(crumb.label) { onOpen?(crumb) }
                    .buttonStyle(ChoiceStyle(isSelected: crumb.isHere))
                    .disabled(crumb.isHere)
            }
        }
        .accessibilityElement(children: .contain)
        .accessibilityLabel(Ja.OrgChart.crumbs)
    }
}

/// Where the screens of one team are reached: the pages of the team the chart is focused on, which a tap on a node of the chart does not open.
struct ChartTeamPages {
    let openPeople: () -> Void
    let openDesk: () -> Void
    let openResults: () -> Void
}

/// The links to the pages of the focused team, on its heading.
struct ChartTeamPagesView: View {
    let pages: ChartTeamPages

    var body: some View {
        FlowLine(spacing: 8) {
            Button(Ja.Tabs.people, action: pages.openPeople)
            Button(Ja.Tabs.desk, action: pages.openDesk)
            Button(Ja.Tabs.results, action: pages.openResults)
        }
        .buttonStyle(.bordered)
        .font(.subheadline)
        .accessibilityElement(children: .contain)
        .accessibilityLabel(Ja.OrgChart.teamPages)
    }
}

/// An org's chart asked for a node the org does not have: it says so, and the way back to the org.
struct ChartNoSuchFocusView: View {
    var onWhole: (() -> Void)?

    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            Text(Ja.OrgChart.noSuchFocus).font(.subheadline).foregroundStyle(.secondary).wrapping()
            Button(Ja.OrgChart.whole) { onWhole?() }.font(.subheadline)
        }
    }
}
#endif
