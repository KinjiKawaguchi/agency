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

/// The screens a team the chart is focused on is reached from, as links on its heading: a tap on a node of the chart does not open them. The desk opens on
/// the team and the results on its org, as the web's links do (`web/src/orgchart/TeamPages.tsx`); the participants' page is not scoped there either.
struct ChartScreenLinks {
    let openPeople: () -> Void
    let openDesk: (TeamScope) -> Void
    let openResults: (String) -> Void
}

/// The links on the heading of the focused team `scope`: the participants (all of them), its requests, and its org's results.
struct ChartScreenLinksView: View {
    let links: ChartScreenLinks
    let scope: TeamScope

    var body: some View {
        FlowLine(spacing: 8) {
            Button(Ja.OrgChart.everything(Ja.Tabs.people), action: links.openPeople)
            Button(Ja.OrgChart.ofTeam(Ja.Tabs.desk)) { links.openDesk(scope) }
            Button(Ja.OrgChart.ofOrg(Ja.Tabs.results)) { links.openResults(scope.org) }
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
