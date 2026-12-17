#if canImport(SwiftUI) && canImport(WebKit) && canImport(Network)
import AgencyAPI
import AgencyModel
import SwiftUI

/// The author's page of a request, in a frame of its own under a band that says whose it is and that it is not a screen of the app. While the page runs, its frame is the page's web view; when it cannot be
/// drawn here, hung, or was closed, the author's words for what it shows stand in its place with one line of ours that says why. The block owns the page's host: the host's page is let go when the block
/// leaves the screen.
struct PageBlock: View {
    let author: String
    let page: Explanation.Page
    @State private var host: PageHost
    @Environment(\.scenePhase) private var scenePhase

    init(author: String, page: Explanation.Page) {
        self.author = author
        self.page = page
        _host = State(initialValue: PageHost(page: page, makeSession: PageHost.makeRealSession))
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 6) {
            band
            content
            Text(Ja.InboxItem.pageHiddenNote).font(.caption).foregroundStyle(.secondary).wrapping()
        }
        .task { await host.start() }
        .onChange(of: scenePhase, initial: true) { _, phase in host.appIs(active: Self.isActive(phase)) }
        .onDisappear { host.close() }
    }

    /// An iPhone that is not in front is about to be suspended, so a page is not shown from the moment its scene is not active; a Mac's window is shown while the app is in the background but not hidden (its window says so).
    static func isActive(_ phase: ScenePhase) -> Bool {
        #if os(iOS)
        phase == .active
        #else
        phase != .background
        #endif
    }

    private var band: some View {
        HStack(spacing: 8) {
            Text(Ja.InboxItem.page(author: author)).font(.footnote.weight(.bold))
            Text(Ja.InboxItem.pageNotApp).font(.footnote).foregroundStyle(.secondary)
            Spacer(minLength: 0)
        }
    }

    @ViewBuilder
    private var content: some View {
        switch host.state {
        case .starting, .drawn:
            PageFrameView(host: host)
                .frame(maxWidth: .infinity, minHeight: 420)
                .overlay(alignment: .center) { if host.state == .starting { Text(Ja.InboxItem.pageDrawing).font(.footnote).foregroundStyle(.secondary) } }
        case .words(let reason):
            VStack(alignment: .leading, spacing: 6) {
                if let line = Self.line(for: reason) { Text(line).font(.footnote).foregroundStyle(.secondary).wrapping() }
                AuthoredText(text: page.fallback).font(.body).wrapping()
            }
        }
    }

    /// Why the words stand in the page's place; a page the screen closed has nothing drawn at all.
    static func line(for reason: RequestPageState.Reason) -> String? {
        switch reason {
        case .scriptsAreOff, .couldNotLoad: Ja.InboxItem.pageNotDrawn
        case .hung: Ja.InboxItem.pageEnded
        case .closed: nil
        }
    }
}
#endif
