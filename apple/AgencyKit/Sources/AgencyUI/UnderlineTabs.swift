#if canImport(SwiftUI)
import SwiftUI

/// The tabs of a screen and the switches between views of one page (a period, a page of a screen): the one shown is underlined in the ink and a little heavier, the others
/// have no mark, and one hairline runs under all of them. No pill and no tray (the owner's flat rules, agency#1538). The width is shared equally while every word fits at its own
/// size; when they do not (five tabs with long words on a phone), each tab keeps the width of its word and the row scrolls sideways, with the tab that is shown kept in view.
struct UnderlineTabs<Value: Hashable>: View {
    let items: [Value]
    let title: (Value) -> String
    /// What the tabs are, said by VoiceOver before the tab ("組織" before "組織図"): a name for the group, which a segmented picker had and buttons do not.
    var label: String?
    @Binding var selection: Value
    @Environment(\.accessibilityReduceMotion) private var reducesMotion

    /// The room a tab keeps at each side of its word when the row scrolls.
    private static var inset: CGFloat { 12 }

    var body: some View {
        // The first row that fits is the one drawn: the equal one when the words fit at their own size, the scrolling one when they do not.
        ViewThatFits(in: .horizontal) {
            row(isScrolling: false)
            ScrollViewReader { proxy in
                ScrollView(.horizontal, showsIndicators: false) {
                    row(isScrolling: true)
                }
                .onChange(of: selection) { _, shown in withAnimation(Motion.scroll(reducesMotion: reducesMotion)) { proxy.scrollTo(shown, anchor: .center) } }
                .onAppear { proxy.scrollTo(selection, anchor: .center) }
            }
        }
        .overlay(alignment: .bottom) { Theme.hairline.frame(height: 1) }
        .named(label)
    }

    private func row(isScrolling: Bool) -> some View {
        HStack(spacing: 0) {
            ForEach(items, id: \.self) { item in
                let isShown = item == selection
                Button { selection = item } label: {
                    // The room is the word's in bold, so that choosing a tab does not move the others; in equal shares it is the widest word's, so that a row whose shares
                    // are narrower than its widest word is not taken to fit.
                    ZStack {
                        if isScrolling {
                            Text(title(item)).font(.subheadline.weight(.bold)).lineLimit(1).hidden()
                        } else {
                            ForEach(items, id: \.self) { other in Text(title(other)).font(.subheadline.weight(.bold)).lineLimit(1).hidden() }
                        }
                        Text(title(item))
                            .font(.subheadline.weight(isShown ? .bold : .regular))
                            .foregroundStyle(isShown ? Color.primary : Color.secondary)
                            .lineLimit(1)
                    }
                    .padding(.horizontal, isScrolling ? Self.inset : 0)
                    .frame(maxWidth: isScrolling ? nil : .infinity, minHeight: Theme.minTarget)
                    .overlay(alignment: .bottom) { if isShown { Color.primary.frame(height: Theme.underline) } }
                    .contentShape(Rectangle())
                }
                .buttonStyle(.plain)
                .accessibilityAddTraits(isShown ? .isSelected : [])
                .id(item)
            }
        }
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
