#if canImport(SwiftUI)
import AgencyModel
import SwiftUI

/// What the desk says when it was asked to show only one team: that it does, or that the account has no such team and every team is shown, with the one link
/// that shows every team. One line in the secondary colour above the pile, as the web's (`desk-scope`); nothing when every team is shown.
struct DeskScopeLine: View {
    let scope: DeskScope
    var onShowAll: (() -> Void)?

    var body: some View {
        if let words {
            VStack(alignment: .leading, spacing: 4) {
                Text(words).font(.subheadline).foregroundStyle(.secondary).wrapping()
                Button(Ja.Desk.showAllTeams) { onShowAll?() }.font(.subheadline)
            }
        }
    }

    /// The words of the line; `nil` when there is nothing to say.
    private var words: String? {
        switch scope {
        case .all, .reading: nil
        case .team(let label): Ja.Desk.onlyTeam(label)
        case .missing(let id): Ja.Desk.noSuchTeam(id)
        }
    }
}
#endif
