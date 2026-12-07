#if canImport(SwiftUI)
import AgencyModel
import SwiftUI

/// Text that people and agents wrote (`docs/apple.md`, "Links and selection"): the words as written, with the web addresses in them opened in the default browser outside the app,
/// and selectable. What may be a link is decided in `LinkedText` and nowhere else; the action below is a second line behind it, so that a link made by anything else
/// in the view (a Markdown link) is opened only when it is one of those too.
struct AuthoredText: View {
    let text: String
    /// Where a bare `#123` leads, when the team's repository is known.
    var repository: GitHubRepository?
    /// Words of the app set right after the author's, in the secondary colour and never a link (whether a checklist item is done).
    var trailing = ""

    var body: some View {
        Text(LinkedText.attributed(text, repository: repository) + trailingWords)
            .textSelection(.enabled)
            .environment(\.openURL, Self.openAction)
    }

    private var trailingWords: AttributedString {
        var words = AttributedString(trailing)
        words.foregroundColor = Color.secondary
        return words
    }

    /// Opens a link in the system's browser when `LinkTarget` allows it, and does nothing otherwise.
    static let openAction = OpenURLAction { LinkTarget.isOpenable($0) ? .systemAction : .discarded }
}
#endif
