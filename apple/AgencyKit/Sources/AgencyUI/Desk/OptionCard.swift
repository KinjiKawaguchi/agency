#if canImport(SwiftUI)
import AgencyAPI
import AgencyModel
import SwiftUI

/// One option of a request: the owner taps it to pick it, and taps it again to let go.
struct OptionCard: View {
    let option: RequestOption
    let isPicked: Bool
    let isEnabled: Bool
    /// The request's page recommends this option: told as the page's, apart from the author's recommendation, and it picks nothing.
    var isPageRecommended = false
    /// The key that picks it (1 to 9 by its place), or `nil` for the tenth and after.
    var key: Character?
    let onTap: () -> Void

    @Environment(\.typing) private var typing
    @Environment(\.isBehindSheet) private var isBehindSheet

    var body: some View {
        Button(action: onTap) {
            HStack(alignment: .top, spacing: 10) {
                Image(systemName: isPicked ? "checkmark.circle.fill" : "circle")
                    .font(.title3)
                    .foregroundStyle(isPicked ? Color.accentColor : .secondary)
                VStack(alignment: .leading, spacing: 4) {
                    Text(option.text)
                        .font(.body.weight(.semibold))
                        .multilineTextAlignment(.leading)
                        .wrapping()
                    if option.isRecommended {
                        Tag(text: Ja.InboxItem.recommended, color: .green)
                    }
                    if isPageRecommended {
                        Tag(text: Ja.InboxItem.pageRecommendsMark, color: .secondary)
                    }
                    if let detail = option.detail {
                        Text(detail)
                            .font(.footnote)
                            .foregroundStyle(.secondary)
                            .multilineTextAlignment(.leading)
                            .wrapping()
                    }
                }
            }
            .card(selected: isPicked)
        }
        .buttonStyle(.plain)
        .disabled(!isEnabled)
        .pickedByKey(key, label: option.text, isBound: DeskKeys.bindsOptionKeys(isTyping: typing?.isTyping == true, isBehindSheet: isBehindSheet))
        // A toggle: VoiceOver says the option is picked or not, and pressing the picked one lets go of it.
        .accessibilityAddTraits(isPicked ? [.isToggle, .isSelected] : .isToggle)
    }
}
#endif
