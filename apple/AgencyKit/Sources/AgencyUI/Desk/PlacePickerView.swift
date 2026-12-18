#if canImport(SwiftUI)
import AgencyAPI
import AgencyModel
import AgencyProtocol
import SwiftUI

/// The place of the page the words are about: the whole request, or one of the places the relay listed. A chosen place the page no longer lists stays chosen and is shown.
struct PlacePickerView: View {
    let report: PageReport
    let place: PagePlace?
    let isEnabled: Bool
    let onPlace: (PagePlace?) -> Void

    var body: some View {
        let places = report.places ?? []
        if !places.isEmpty || place != nil {
            let chosen = place.map { NodeLabel.shown($0.heading) } ?? Ja.InboxItem.wholeRequest
            VStack(alignment: .leading, spacing: 4) {
                Text(Ja.InboxItem.placeLabel).font(.footnote).foregroundStyle(.secondary).wrapping()
                Menu {
                    Button(Ja.InboxItem.wholeRequest) { onPlace(nil) }
                    ForEach(places, id: \.id) { place in
                        Button(NodeLabel.shown(place.heading)) { onPlace(place) }
                    }
                } label: {
                    Text(chosen).lineLimit(1).frame(maxWidth: .infinity, alignment: .leading)
                }
                .disabled(!isEnabled)
                .accessibilityLabel(Ja.InboxItem.placeLabel)
                .accessibilityValue(chosen)
            }
        }
    }
}

/// The field the owner writes the note in: a plain text where a rendering cannot draw an editable field.
struct NoteField: View {
    let text: String
    var isStatic = false
    let isEnabled: Bool
    let onText: @MainActor @Sendable (String) -> Void
    @FocusState private var isFocused: Bool
    @Environment(\.typing) private var typing

    var body: some View {
        if isStatic {
            Text(text.isEmpty ? " " : text)
                .font(.body).lineLimit(10).wrapping().padding(Theme.spacing)
                .overlay(RoundedRectangle(cornerRadius: Theme.panelCorner).stroke(Theme.hairline))
        } else {
            TextField("", text: Binding(get: { text }, set: { onText($0) }), axis: .vertical)
                .lineLimit(3...10)
                .focused($isFocused)
                .reportsTyping(isFocused, to: typing)
                .disabled(!isEnabled)
                .padding(Theme.spacing)
                .overlay(RoundedRectangle(cornerRadius: Theme.panelCorner).stroke(Theme.hairline))
        }
    }
}
#endif
