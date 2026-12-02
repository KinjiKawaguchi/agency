#if canImport(SwiftUI)
import AgencyAPI
import AgencyModel
import SwiftUI

/// The funding sources, then each team's token use. The content only: the screen around it adds the title,
/// pull to reload and the banners.
struct CostsContent: View {
    let funding: [FundingSummary]
    let teams: [CostsTeam]
    let days: Int
    let now: Date
    var onChoose: ((Int) -> Void)?
    var selectedDay: String?
    var onTryAgain: (() -> Void)?

    var body: some View {
        VStack(alignment: .leading, spacing: Theme.spacing) {
            Text(Ja.Costs.funding).font(.title3.weight(.semibold)).wrapping()
            if funding.isEmpty {
                Text(Ja.Costs.noFunding).font(.subheadline).foregroundStyle(.secondary).wrapping()
            }
            ForEach(funding, id: \.id) { FundingCard(source: $0, now: now) }
            if !teams.isEmpty { period }
            ForEach(teams) { TeamTokens(team: $0, selectedDay: selectedDay, onTryAgain: onTryAgain).padding(.top, 12) }
        }
    }

    private var period: some View {
        VStack(alignment: .leading, spacing: 6) {
            Text(Ja.Costs.period).font(.subheadline.weight(.semibold)).foregroundStyle(.secondary).padding(.top, 12)
            UnderlineTabs(items: CostsStore.periods, title: Ja.Costs.days, label: Ja.Costs.period, selection: Binding(get: { days }, set: { onChoose?($0) }))
            Text(Ja.Costs.estimate).font(.caption).foregroundStyle(.secondary).wrapping()
        }
    }
}
#endif
