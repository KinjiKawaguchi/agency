#if canImport(SwiftUI)
import AgencyModel
import SwiftUI

/// What was decided, in the place of the box to decide: the request's options with the chosen one marked, and the words sent with the decision.
struct DecidedBoxView: View {
    let decided: DecidedRequest

    var body: some View {
        VStack(alignment: .leading, spacing: Theme.spacing) {
            if !decided.options.isEmpty {
                VStack(alignment: .leading, spacing: 8) {
                    ForEach(decided.options) { option in optionRow(option) }
                }
                .accessibilityElement(children: .contain)
                .accessibilityLabel(Ja.InboxItem.options)
            }
            if let line = decided.chosenLine {
                Text(line).font(.subheadline.weight(.semibold)).wrapping()
            }
            if let words = decided.words {
                VStack(alignment: .leading, spacing: 4) {
                    Text(words.isComment ? Ja.InboxItem.Decided.yourComment : Ja.InboxItem.Decided.yourNote).font(.footnote).foregroundStyle(.secondary)
                    Text(words.text).font(.body).wrapping()
                }
            }
        }
        .padding(.vertical, Theme.spacing)
        .frame(maxWidth: .infinity, alignment: .leading)
    }

    private func optionRow(_ option: DecidedRequest.Option) -> some View {
        VStack(alignment: .leading, spacing: 2) {
            HStack(spacing: 8) {
                Text(option.option.text).font(.subheadline.weight(option.isChosen ? .semibold : .regular)).wrapping()
                if option.isChosen { Tag(text: Ja.InboxItem.Decided.chosen) }
                if option.option.isRecommended { Tag(text: Ja.InboxItem.recommended, color: .secondary) }
            }
            if let detail = option.option.detail { Text(detail).font(.footnote).foregroundStyle(.secondary).wrapping() }
        }
        .padding(Theme.spacing)
        .frame(maxWidth: .infinity, alignment: .leading)
        .overlay(RoundedRectangle(cornerRadius: Theme.panelCorner).stroke(option.isChosen ? Color.accentColor : Theme.hairline))
        .accessibilityElement(children: .combine)
        .accessibilityAddTraits(option.isChosen ? .isSelected : [])
    }
}
#endif
