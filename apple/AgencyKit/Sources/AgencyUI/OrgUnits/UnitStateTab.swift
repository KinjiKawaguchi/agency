#if canImport(SwiftUI)
import AgencyAPI
import AgencyModel
import SwiftUI

/// The 状態 tab of a unit's page: what is happening in the unit now (`web/src/pages/org-chart/ui/tabs/state/StateTab.tsx`). This part is the participants of the unit's teams by what they are doing,
/// the teams it could not read as they are and the work that cannot move, from the teams' views; the stream of what happened comes with its own slice.
struct UnitStateTab: View {
    let participants: UnitParticipants
    /// The owner's plugins of the unit, with the org and unit they are of and the name of a unit of the org; `nil` draws none.
    var plugins: PluginsScope?
    /// The owner's say in who may write to the unit's team; `nil` for a unit that is no team or a viewer who holds no root key.
    var custody: TalkCustodyScope?
    /// "Talk to" on an agent the node says may be written to; `nil` offers none.
    var talk: TalkEntry?
    let onTryAgain: () -> Void

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: Theme.spacing) {
                if let plugins { UnitPluginPanels(store: plugins.store, org: plugins.org, unit: plugins.unit, label: plugins.label) }
                if let custody { UnitTalkCustody(scope: custody) }
                Text(Ja.UnitState.title).font(.headline)
                UnitParticipantsView(participants: participants, talk: talk, onTryAgain: onTryAgain)
            }
            .padding(.horizontal, Theme.gutter)
            .padding(.vertical, Theme.spacing)
            .frame(maxWidth: .infinity, alignment: .leading)
        }
        .polling { if let plugins { await plugins.store.refresh(org: plugins.org, unit: plugins.unit) } }
        // What waits for the root key is read by org: another org's read starts again.
        .polling(id: custody?.org) { if let custody { await custody.store.refresh(org: custody.org) } }
    }
}

/// The plugins of one unit: where to read them from, whose they are, and how to name a unit of the org.
struct PluginsScope: Sendable {
    let store: UnitPluginsStore
    let org: String
    let unit: String
    let label: @Sendable (String) -> String
}
#endif
