#if canImport(SwiftUI)
import AgencyAPI
import AgencyModel
import SwiftUI

/// The units above a unit's page, `… › grandparent › parent`, each of which opens that unit; the ones folded away above them are only counted.
struct UnitCrumbsRow: View {
    let crumbs: UnitCrumbs
    let onOpen: (String) -> Void

    var body: some View {
        ScrollView(.horizontal, showsIndicators: false) {
            HStack(spacing: 4) {
                if crumbs.hidden > 0 {
                    Text(Ja.OrgUnits.Page.crumbsHidden).foregroundStyle(.secondary).accessibilityLabel(Ja.OrgUnits.moreAbove(crumbs.hidden))
                }
                ForEach(Array(crumbs.shown.enumerated()), id: \.element.id) { index, unit in
                    if index > 0 || crumbs.hidden > 0 { separator }
                    Button(unit.label) { onOpen(unit.id) }
                        .buttonStyle(.plain)
                        .foregroundStyle(.secondary)
                        .lineLimit(1)
                        .frame(minHeight: 44)
                        .contentShape(Rectangle())
                }
            }
            .font(.footnote)
        }
        .accessibilityElement(children: .contain)
        .accessibilityLabel(Ja.OrgUnits.above)
    }

    private var separator: some View { Text(Ja.OrgUnits.Page.crumbsSeparator).foregroundStyle(.tertiary).accessibilityHidden(true) }
}
#endif
