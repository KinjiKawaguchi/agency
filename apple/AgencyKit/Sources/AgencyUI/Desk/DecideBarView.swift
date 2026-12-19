#if canImport(SwiftUI)
import AgencyModel
import SwiftUI

/// The bar at the bottom, fixed to the tab bar with no gap: a way to the box to decide from anywhere in a long exchange. Its buttons open the sheet that holds the
/// box; sending is the sheet's.
struct DecideBarView: View {
    let bar: DecideBar
    /// Why the last send failed, when it did: the box that says it can be out of sight (this bar is shown only then), so the bar says it too, above its buttons.
    var failure: String?
    /// The explanation is not the one the owner was shown: the bar's buttons wait until they have read it.
    var isHeld = false
    let onOpen: () -> Void

    var body: some View {
        VStack(alignment: .leading, spacing: 6) {
            if let failure {
                Text(Ja.Paper.sendFailed(failure)).font(.footnote).foregroundStyle(Theme.danger).wrapping().notice(Theme.danger)
            }
            buttons
        }
        .padding(.horizontal, Theme.gutter)
        .padding(.vertical, 8)
        .background(.bar)
        .overlay(alignment: .top) { Divider() }
        .accessibilityElement(children: .contain)
        .accessibilityLabel(Ja.InboxItem.barLabel)
    }

    /// Side by side when the whole label of the main button fits on one line; otherwise one above the other, each the width of the bar, the main one first, so that the name of the option is never cut.
    private var buttons: some View {
        ViewThatFits(in: .horizontal) {
            HStack(spacing: 8) { mainButton(lineLimit: 1); commentButton }
            VStack(spacing: 8) { mainButton(lineLimit: nil); commentButton }
        }
    }

    private func mainButton(lineLimit: Int?) -> some View {
        Button(action: onOpen) {
            Text(bar.mainLabel).font(.headline).lineLimit(lineLimit).multilineTextAlignment(.center)
                .fixedSize(horizontal: false, vertical: true).frame(maxWidth: .infinity, minHeight: 44)
        }
        .buttonStyle(.borderedProminent)
        .disabled(isHeld)
    }

    @ViewBuilder private var commentButton: some View {
        if bar.showsComment {
            Button(action: onOpen) {
                Text(Ja.InboxItem.barComment).font(.headline).frame(maxWidth: .infinity, minHeight: 44)
            }
            .buttonStyle(.bordered)
            .disabled(isHeld)
        }
    }
}
#endif
