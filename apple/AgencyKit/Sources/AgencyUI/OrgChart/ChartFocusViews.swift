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

/// The screens a team the chart is focused on is reached from, as links on its heading: a tap on a node of the chart does not open them. They are the
/// participants' page, the desk and the results as they are, with everyone's and every team's: none of them is scoped to the team (or to the org) yet.
struct ChartScreenLinks {
    let openPeople: () -> Void
    let openDesk: () -> Void
    let openResults: () -> Void
}

/// The links on the heading of the focused team, each named for what it shows: all of it.
struct ChartScreenLinksView: View {
    let links: ChartScreenLinks

    var body: some View {
        FlowLine(spacing: 8) {
            Button(Ja.OrgChart.everything(Ja.Tabs.people), action: links.openPeople)
            Button(Ja.OrgChart.everything(Ja.Tabs.desk), action: links.openDesk)
            Button(Ja.OrgChart.everything(Ja.Tabs.results), action: links.openResults)
        }
        .buttonStyle(.bordered)
        .font(.subheadline)
        .accessibilityElement(children: .contain)
        .accessibilityLabel(Ja.OrgChart.screenLinks)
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
