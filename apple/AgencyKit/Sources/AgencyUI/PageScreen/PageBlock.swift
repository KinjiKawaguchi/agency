#if canImport(SwiftUI) && canImport(WebKit) && canImport(Network)
import AgencyAPI
import AgencyModel
import SwiftUI

/// The author's page of a request, in a frame of its own under a band that says whose it is and that it is not a screen of the app. While the page runs, its frame is the page's web view; when it cannot be
/// drawn here, hung, or was closed, the author's words for what it shows stand in its place with one line of ours that says why. The block is keyed by the page's content, and the run under it owns the page's host: the host's page is let go when the run
/// leaves the screen, and when the page is replaced by another.
struct PageBlock: View {
    let author: String
    let page: Explanation.Page
    /// The page fills what the block is given, edge to edge, instead of standing in a frame of its own height.
    var isFilling = false

    /// A host is made for one page and draws it until it is let go, so the block under it is made again, with a host of the new page, when the page is not the same one: a request whose
    /// explanation was replaced while its screen was open must not go on drawing the old page beside the new explanation's words and decision.
    var body: some View {
        PageBlockRun(author: author, page: page, isFilling: isFilling).id(PageKey(page))
    }
}

/// The block of one page, which owns the page's host.
private struct PageBlockRun: View {
    let author: String
    let page: Explanation.Page
    let isFilling: Bool
    @State private var host: PageHost
    @Environment(\.scenePhase) private var scenePhase

    init(author: String, page: Explanation.Page, isFilling: Bool = false) {
        self.author = author
        self.page = page
        self.isFilling = isFilling
        _host = State(initialValue: PageHost(page: page, makeSession: PageHost.makeRealSession))
    }

    var body: some View {
        VStack(alignment: .leading, spacing: isFilling ? 0 : 6) {
            band.padding(.horizontal, isFilling ? Theme.gutter : 0).padding(.vertical, isFilling ? 4 : 0)
            content
            Text(Ja.InboxItem.pageHiddenNote).font(.caption).foregroundStyle(.secondary).wrapping()
                .padding(.horizontal, isFilling ? Theme.gutter : 0).padding(.vertical, isFilling ? 4 : 0)
        }
        .task { await host.start() }
        .onChange(of: scenePhase, initial: true) { _, phase in host.appIs(active: Self.isActive(phase)) }
        .onDisappear { host.close() }
    }

    /// The least height a page that fills its pane keeps: a pane squeezed to nothing would leave a page running that nobody can see.
    static let fillingFloor: CGFloat = 120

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
                .frame(maxWidth: .infinity, minHeight: isFilling ? Self.fillingFloor : 420, maxHeight: isFilling ? .infinity : nil)
                .overlay(alignment: .center) { if host.state == .starting { Text(Ja.InboxItem.pageDrawing).font(.footnote).foregroundStyle(.secondary) } }
        case .words(let reason):
            words(reason)
        }
    }

    /// The author's words in the page's place, with the line that says why; in a filling block they scroll inside it.
    @ViewBuilder
    private func words(_ reason: RequestPageState.Reason) -> some View {
        let column = VStack(alignment: .leading, spacing: 6) {
            if let line = Self.line(for: reason) { Text(line).font(.footnote).foregroundStyle(.secondary).wrapping() }
            AuthoredText(text: page.fallback).font(.body).wrapping()
        }
        if isFilling {
            ScrollView { column.padding(Theme.gutter).frame(maxWidth: .infinity, alignment: .leading) }
        } else {
            column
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
