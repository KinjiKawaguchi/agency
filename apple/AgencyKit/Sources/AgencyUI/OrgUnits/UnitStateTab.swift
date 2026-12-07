#if canImport(SwiftUI)
import AgencyAPI
import AgencyModel
import SwiftUI

/// The 状態 tab of a unit's page: what is happening in the unit now (`web/src/units/tabs/state/StateTab.tsx`). This part is the participants of the unit's teams by what they are doing,
/// what each team says of itself and the work that cannot move, from the teams' views; the stream of what happened comes with its own slice.
struct UnitStateTab: View {
    let participants: UnitParticipants
    /// "Talk to" on an agent the node says may be written to; `nil` offers none.
    var talk: TalkEntry?
    let onOpenTeamDesk: (TeamScope) -> Void
    let onTryAgain: () -> Void

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: Theme.spacing) {
                Text(Ja.UnitState.title).font(.headline)
                UnitParticipantsView(participants: participants, talk: talk, onOpenTeamDesk: onOpenTeamDesk, onTryAgain: onTryAgain)
            }
            .padding(.horizontal, Theme.gutter)
            .padding(.vertical, Theme.spacing)
            .frame(maxWidth: .infinity, alignment: .leading)
        }
    }
}
#endif
