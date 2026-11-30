#if canImport(SwiftUI)
import AgencyModel
import SwiftUI

/// The bar at the bottom, fixed to the tab bar with no gap: a way to the box to decide from anywhere in a long exchange. Its buttons open the sheet that holds the
/// box; sending is the sheet's.
struct DecideBarView: View {
    let bar: DecideBar
    /// The explanation is not the one the owner was shown: the bar's buttons wait until they have read it.
    var isHeld = false
    let onOpen: () -> Void

    var body: some View {
        HStack(spacing: 8) {
            Button(action: onOpen) {
                Text(bar.mainLabel).font(.headline).lineLimit(2).multilineTextAlignment(.center).frame(maxWidth: .infinity, minHeight: 44)
            }
            .buttonStyle(.borderedProminent)
            .disabled(isHeld)
            if bar.showsComment {
                Button(action: onOpen) {
                    Text(Ja.InboxItem.barComment).font(.headline).frame(maxWidth: .infinity, minHeight: 44)
                }
                .buttonStyle(.bordered)
                .disabled(isHeld)
            }
        }
        .padding(.horizontal, Theme.gutter)
        .padding(.vertical, 8)
        .background(.bar)
        .overlay(alignment: .top) { Divider() }
        .accessibilityElement(children: .contain)
        .accessibilityLabel(Ja.InboxItem.barLabel)
    }
}
#endif
