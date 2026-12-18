#if canImport(SwiftUI)
import AgencyAPI
import AgencyModel
import SwiftUI

/// The page of one unit (the right side of the org screen, a screen of its own on a phone): its name, who heads it, and the tabs of what the unit has, with the frame of the tab
/// that is shown. Each tab is an empty frame until the slice that fills it, so the page never shows a value the node has not given. Which tabs there are is decided once, by
/// the tabs' own access (`UnitTabRow`): a tab that is not for the viewer is not offered and not mentioned, a row that waits for an answer is not drawn (one bar holds its
/// height) and comes whole, after six seconds at the latest, and a tab asked for that is not there opens the first one that is. The shown tab's content is drawn as soon as
/// its own answer is in, without waiting for the row.
struct UnitPageView<Frame: View, Actions: View>: View {
    /// The unit whose page it is; `nil` for one the chart does not have.
    let unit: ChartUnit?
    /// Who heads the unit, as the chart names them.
    let head: ChartMember?
    /// What each tab needs: its own reads' answer.
    let access: (UnitTab) -> TabAccess
    /// The tab asked for (the one last open): it may be one the viewer does not have, and then the first they have is shown.
    @Binding var requested: UnitTab?
    /// The units above it, which the crumbs over its name open.
    var crumbs = UnitCrumbs(path: [])
    var onOpenUnit: (String) -> Void = { _ in }
    /// Opens the head's own page.
    var onOpenHead: (ChartMember) -> Void = { _ in }
    /// What the head holds beside the unit's name: its own actions, in a group that is named for the unit.
    @ViewBuilder let actions: (ChartUnit) -> Actions
    @ViewBuilder let frame: (UnitTab) -> Frame
    @State private var hasWaitedOut = false
    /// On a phone the page is a screen of its own whose bar already says the unit's name, so the page does not say it again.
    @Environment(\.isUnitPageStacked) private var isStacked

    var body: some View {
        if let unit {
            let row = UnitTabRow(access: access, hasWaitedOut: hasWaitedOut)
            VStack(alignment: .leading, spacing: Theme.spacing) {
                header(unit)
                tabs(unit, row: row)
                if let drawn = row.drawn(requested: requested) {
                    frame(drawn).frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
                }
            }
            .task {
                try? await Task.sleep(for: UnitTabRow.patience)
                hasWaitedOut = true
            }
        } else {
            VStack(alignment: .leading, spacing: 4) {
                Text(Ja.OrgUnits.Page.notFoundTitle).font(.headline)
                Text(Ja.OrgUnits.Page.notFoundText).font(.subheadline).foregroundStyle(.secondary).wrapping()
            }
            .padding(Theme.gutter)
            .frame(maxWidth: .infinity, alignment: .leading)
        }
    }

    private func header(_ unit: ChartUnit) -> some View {
        HStack(alignment: .top, spacing: Theme.spacing) {
            VStack(alignment: .leading, spacing: 2) {
                if !crumbs.isEmpty { UnitCrumbsRow(crumbs: crumbs, onOpen: onOpenUnit) }
                if !isStacked { ExpandableTitle(text: unit.label, font: .title3.weight(.semibold)) }
                if let head { headButton(head) }
            }
            Spacer(minLength: 0)
            HStack(spacing: 4) { actions(unit) }
                .accessibilityElement(children: .contain)
                .accessibilityLabel(Ja.NewTask.actionsLabel(unit.label))
        }
        .padding(.horizontal, Theme.gutter)
    }

    private func headButton(_ head: ChartMember) -> some View {
        Button { onOpenHead(head) } label: {
            Text(Ja.OrgUnits.Page.head(head.label)).font(.subheadline).foregroundStyle(.secondary).wrapping().frame(minHeight: 44, alignment: .leading)
        }
        .buttonStyle(.plain)
    }

    @ViewBuilder
    private func tabs(_ unit: ChartUnit, row: UnitTabRow) -> some View {
        if row.isReady {
            if let shown = row.shown(requested: requested) {
                UnderlineTabs(
                    items: row.tabs, title: \.title, label: Ja.OrgUnits.Page.tabsLabel(unit.label),
                    selection: Binding(get: { shown }, set: { requested = $0 })
                )
                .padding(.horizontal, Theme.gutter)
            }
        } else {
            // One bar holds the row's height while an answer is awaited, so that no tab is put in among the others later.
            Color.clear.frame(height: 40).overlay(alignment: .leading) { SkeletonLines(lines: 1) }.padding(.horizontal, Theme.gutter)
        }
    }
}
#endif
