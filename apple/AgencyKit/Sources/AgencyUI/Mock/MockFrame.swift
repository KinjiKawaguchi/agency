#if canImport(SwiftUI) && canImport(WebKit)
import AgencyModel
import SwiftUI
import WebKit

/// A mock in the body of a request: a design's page the author made, drawn inside a frame of the author's (a visible border, a height the screen sets that the page never
/// changes), under the author's title and attributed to them. The page is taken apart first (`MockTakeOutRunner`, to a fixed point of at most three passes) and drawn only from
/// what that gave, in a web view that fetches nothing and goes nowhere (`MockPageView`); in the frame, and wherever any of that fails or the page tries to leave, stand the
/// author's words about it (`fallback`), which VoiceOver reads in place of the page. It is drawn only in the explanation of a request: never in a notice, a widget or the step
/// that signs a decision (a guard reads the sources).
struct MockFrame: View {
    let title: String
    let page: String
    let fallback: String

    /// The height the screen sets for the frame.
    static let height: CGFloat = 360

    @State private var state = MockFrameState.preparing
    @State private var rules: WKContentRuleList?

    var body: some View {
        VStack(alignment: .leading, spacing: 6) {
            Text(verbatim: title).font(.subheadline.weight(.semibold)).wrapping()
            frame
        }
        .task(id: page) { await prepare() }
    }

    private var frame: some View {
        ZStack {
            if case .page(let cleaned) = state, let rules {
                MockPageView(page: cleaned, rules: rules, onEvent: { state = state.after($0) })
            } else {
                ScrollView { Text(verbatim: fallback).font(.subheadline).foregroundStyle(.secondary).wrapping().padding(Theme.spacing) }
            }
        }
        .frame(maxWidth: .infinity, minHeight: Self.height, maxHeight: Self.height)
        .clipShape(RoundedRectangle(cornerRadius: Theme.corner))
        .overlay(RoundedRectangle(cornerRadius: Theme.corner).stroke(Theme.hairline, lineWidth: 1))
        .accessibilityElement(children: .ignore)
        .accessibilityLabel(fallback)
    }

    /// Takes the page apart and draws what is left; any failure, and a page that did not settle, is the words.
    private func prepare() async {
        state = .preparing
        guard let list = await MockWebViews.ruleList() else {
            state = state.after(.loadFailed)
            return
        }
        rules = list
        let runner = MockTakeOutRunner(rules: list)
        let cleaned = await MockTakeOut.run(page) { try await runner.pass($0) }
        state = state.after(.takenOut(cleaned))
    }
}
#endif
