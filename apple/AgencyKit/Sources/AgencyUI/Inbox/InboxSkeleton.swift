#if canImport(SwiftUI)
import AgencyModel
import SwiftUI

/// The inbox before the node has answered: the words the app knows, and a bar where a number, a name, a time or a title will be. The shape of
/// the cards is the shape of the real ones. No number is made up.
struct InboxSkeleton: View {
    /// Whether the band of the filter and search icons stands above the kinds, as it does over the loaded list, so that nothing moves down when the answer comes. A single decided
    /// request has no band, and says so.
    var holdsFilterBand = true

    var body: some View {
        VStack(alignment: .leading, spacing: Theme.spacing) {
            if holdsFilterBand {
                InboxFilterBand(query: .constant(InboxQuery()), line: "", isFilterOpen: .constant(false), isEnabled: false)
            }
            InboxKindChips(filter: .constant(.all), isEnabled: false)
            ForEach(0..<3, id: \.self) { _ in card }
        }
        .accessibilityElement(children: .ignore)
        .accessibilityLabel(Ja.Inbox.loading)
    }

    private var card: some View {
        VStack(alignment: .leading, spacing: 6) {
            HStack {
                Text("acme / app").font(.caption)
                Spacer(minLength: 0)
                Text("3 日前").font(.caption)
            }
            Text("Placeholder title of a request that wraps onto a second line").font(.headline).lineLimit(2)
            Text("Placeholder drafter and who is waiting").font(.footnote).lineLimit(1)
        }
        .redacted(reason: .placeholder)
        .card()
    }
}
#endif
