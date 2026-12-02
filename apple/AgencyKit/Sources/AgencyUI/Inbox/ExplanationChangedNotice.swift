#if canImport(SwiftUI)
import AgencyModel
import SwiftUI

/// Said when the runtime has replaced the explanation while the owner has the request open: the signature does not cover what the owner read, so the change is shown before
/// they decide, and what sends waits until they say they have read it. It is a notice (a rule at its left, in the plain secondary color) with one button, not an alert of the app, and
/// the new explanation stands below it, already shown.
struct ExplanationChangedNotice: View {
    let onRead: () -> Void

    var body: some View {
        VStack(alignment: .leading, spacing: 10) {
            Text(Ja.InboxItem.explanationChanged).font(.subheadline).wrapping()
            Button(Ja.InboxItem.explanationChangedRead, action: onRead).buttonStyle(.bordered)
        }
        .notice(.secondary)
        .accessibilityElement(children: .contain)
    }
}
#endif
