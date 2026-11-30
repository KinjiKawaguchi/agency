#if canImport(SwiftUI)
import AgencyModel
import SwiftUI

/// The choice of what the inbox shows: all, or one group. One row of equal buttons; the chosen one is lifted.
struct InboxKindChips: View {
    @Binding var filter: InboxFilter
    var groups = InboxKindGroups.standard
    var isEnabled = true

    var body: some View {
        HStack(spacing: 2) {
            chip(Ja.Inbox.filterAll, .all)
            ForEach(groups) { chip($0.heading, .group($0.id)) }
        }
        .padding(3)
        .background(Theme.card, in: RoundedRectangle(cornerRadius: Theme.corner))
        .accessibilityElement(children: .contain)
        .accessibilityLabel(Ja.Inbox.kindsLabel)
    }

    private func chip(_ text: String, _ value: InboxFilter) -> some View {
        let isChosen = filter == value
        return Button { filter = value } label: {
            Text(text)
                .font(.footnote.weight(isChosen ? .bold : .regular))
                .lineLimit(1)
                .minimumScaleFactor(0.8)
                .frame(maxWidth: .infinity, minHeight: 36)
                .foregroundStyle(isChosen ? Color.primary : Color.secondary)
                .background(isChosen ? AnyShapeStyle(.background) : AnyShapeStyle(Color.clear), in: RoundedRectangle(cornerRadius: 9))
        }
        .buttonStyle(.plain)
        .disabled(!isEnabled)
        .accessibilityAddTraits(isChosen ? .isSelected : [])
    }
}

#endif
