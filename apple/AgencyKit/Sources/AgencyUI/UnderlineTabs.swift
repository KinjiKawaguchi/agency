#if canImport(SwiftUI)
import SwiftUI

/// The tabs of a screen and the switches between views of one page (a period, a page of a screen): the one shown is underlined in the ink and a little heavier, the others
/// have no mark, and one hairline runs under all of them. No pill and no tray (the owner's flat rules, agency#1538). The width is shared equally, and a word that does
/// not fit shrinks a little rather than wrapping.
struct UnderlineTabs<Value: Hashable>: View {
    let items: [Value]
    let title: (Value) -> String
    /// What the tabs are, said by VoiceOver before the tab ("組織" before "組織図"): a name for the group, which a segmented picker had and buttons do not.
    var label: String?
    @Binding var selection: Value

    var body: some View {
        HStack(spacing: 0) {
            ForEach(items, id: \.self) { item in
                let isShown = item == selection
                Button { selection = item } label: {
                    Text(title(item))
                        .font(.subheadline.weight(isShown ? .bold : .regular))
                        .foregroundStyle(isShown ? Color.primary : Color.secondary)
                        .lineLimit(1)
                        .minimumScaleFactor(0.8)
                        .frame(maxWidth: .infinity, minHeight: 40)
                        .overlay(alignment: .bottom) { if isShown { Color.primary.frame(height: Theme.underline) } }
                        .contentShape(Rectangle())
                }
                .buttonStyle(.plain)
                .accessibilityAddTraits(isShown ? .isSelected : [])
            }
        }
        .overlay(alignment: .bottom) { Theme.hairline.frame(height: 1) }
        .named(label)
    }
}

private extension View {
    @ViewBuilder
    func named(_ label: String?) -> some View {
        if let label {
            accessibilityElement(children: .contain).accessibilityLabel(label)
        } else {
            self
        }
    }
}
#endif
