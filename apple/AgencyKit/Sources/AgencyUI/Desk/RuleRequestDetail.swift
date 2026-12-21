#if canImport(SwiftUI)
import AgencyModel
import SwiftUI

/// A request the node filed itself because a plugin's rule is broken, open (the owner's mock, form B): what says which unit and plugin, since when, where the rule and its figures are, and the
/// link to the unit's page. It has no box to decide: the node closes it when the rule is kept again.
struct RuleRequestDetail: View {
    let item: DeskItem
    let rule: RuleRequest
    @Environment(\.seeUnit) private var seeUnit

    var body: some View {
        VStack(alignment: .leading, spacing: Theme.spacing) {
            AuthoredText(text: item.title).font(.title2.bold()).multilineTextAlignment(.leading).wrapping()
            HStack(alignment: .firstTextBaseline, spacing: 8) {
                Tag(text: Ja.RuleRequest.mark, color: Theme.warning)
                Text(Ja.RuleRequest.since(JaFormat.slashDateTime(rule.since.date))).font(.footnote).foregroundStyle(.secondary).wrapping()
            }
            Text(Ja.RuleRequest.note).font(.body).wrapping()
            if let seeUnit {
                Button { seeUnit(UnitRoute(org: item.org, unit: item.team)) } label: {
                    Text(Ja.RuleRequest.seeUnit).font(.subheadline.weight(.semibold))
                }
                .buttonStyle(.bordered)
            }
        }
    }
}
#endif
