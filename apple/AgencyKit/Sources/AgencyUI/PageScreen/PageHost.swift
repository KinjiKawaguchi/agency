#if canImport(WebKit) && canImport(Network)
import AgencyAPI
import AgencyModel
import Foundation
import Observation
import WebKit

/// What `PageHost` needs of a session of a page: `PageSession` is the real one, and a test gives another that says its words when it is told to.
@MainActor
protocol PageSessioning: AnyObject {
    var view: WKWebView? { get }
    func loadRelay()
    func deliver(html: String, fallback: String, scripts: Bool)
    func viewIsShown(_ isShown: Bool)
    func end()
}

extension PageSession: PageSessioning {}

/// The pages that hung in this app run, counted: after `PageHangCap.limit` of them no page runs scripts until the app is opened again.
@MainActor
@Observable
final class PageHangCapKeeper {
    private(set) var cap: PageHangCap

    init(cap: PageHangCap = .forThisSystem) { self.cap = cap }

    /// The one of this run.
    static let shared = PageHangCapKeeper()

    func recordAHang() { cap = cap.afterAHang() }
}

/// One request's page, from its start to its close: makes the session, gives the relay the page when the relay says it is ready, and says what the screen draws (`state`) and which view (`view`). It owns
/// the session and nothing else owns the view; it holds neither after the page is let go (the page hung, or the screen closed), and what its closures hold of it is weak, so that a screen that closes is
/// freed with the page.
///
/// This is the only place in the app that gives a page scripts: `deliver(... scripts: true)` below, and only when the run's cap (`PageHangCap`) allows scripts and the session was made (it is not when a
/// gate of `PageScriptGate` is unmet).
@MainActor
@Observable
final class PageHost {
    typealias MakeSession = @MainActor (_ onWord: @escaping @MainActor (PageRelayWord) -> Void, _ onHang: @escaping @MainActor () -> Void) async -> (any PageSessioning)?

    private(set) var state = RequestPageState.starting
    private(set) var session: (any PageSessioning)?
    @ObservationIgnored private let page: Explanation.Page
    @ObservationIgnored private let keeper: PageHangCapKeeper
    @ObservationIgnored private let makeSession: MakeSession
    @ObservationIgnored private let secondsToBeReady: Double
    @ObservationIgnored private var isDelivered = false
    @ObservationIgnored private var shown = PageShown()
    @ObservationIgnored private var readyWatch: Task<Void, Never>?

    /// `secondsToBeReady` is how long the relay may take to say it is ready before the words stand in the page's place.
    init(page: Explanation.Page, keeper: PageHangCapKeeper = .shared, secondsToBeReady: Double = 20, makeSession: @escaping MakeSession = PageHost.makeRealSession) {
        self.page = page
        self.keeper = keeper
        self.secondsToBeReady = secondsToBeReady
        self.makeSession = makeSession
    }

    /// The page's view, while the page is not let go.
    var view: WKWebView? { session?.view }

    /// Makes the session and loads the relay. A page is not started twice, and not after the screen closed.
    func start() async {
        guard state == .starting, session == nil else { return }
        guard keeper.cap.allowsScripts else { return letGo(.scriptsAreOff) }
        let made = await makeSession({ [weak self] word in self?.heard(word) }, { [weak self] in self?.hung() })
        guard state == .starting else { made?.end(); return }
        guard let made else { return letGo(.scriptsAreOff) }
        session = made
        made.viewIsShown(shown.isShown)
        made.loadRelay()
        let secondsToBeReady = secondsToBeReady
        readyWatch = Task { [weak self] in
            try? await Task.sleep(for: .seconds(secondsToBeReady))
            guard !Task.isCancelled else { return }
            self?.relayDidNotComeUp()
        }
    }

    /// The page's window is shown or not (it is in a window, the window is on screen and not covered, and the app is not hidden).
    func windowIs(shown isShown: Bool) { tell(shown.windowIs(shown: isShown)) }

    /// The app's scene is active or not: a page that is not shown is not told hung for the time it is not (`PageSession.viewIsShown`), and an iPhone that is about to suspend the app has been told before it does.
    func appIs(active isActive: Bool) { tell(shown.appIs(active: isActive)) }

    private func tell(_ next: PageShown) {
        guard next != shown else { return }
        shown = next
        session?.viewIsShown(next.isShown)
    }

    /// The screen of the page is closed: the session ends and nothing is held.
    func close() {
        let ending = session
        letGo(.closed)
        ending?.end()
    }

    private func heard(_ word: PageRelayWord) {
        switch word {
        case .ready: deliverOnce()
        case .drawn: state = state.after(.drawn)
        case .beat, .moved: break
        }
    }

    private func deliverOnce() {
        guard !isDelivered, state == .starting, let session else { return }
        isDelivered = true
        readyWatch?.cancel()
        session.deliver(html: page.html, fallback: page.fallback, scripts: true)
    }

    private func hung() {
        guard session != nil else { return }
        keeper.recordAHang()
        letGo(.hung)
    }

    private func relayDidNotComeUp() {
        let ending = session
        letGo(.couldNotLoad)
        ending?.end()
    }

    /// The page is let go: the words stand in its place, and nothing here holds the session or its view any more.
    private func letGo(_ event: RequestPageState.Event) {
        readyWatch?.cancel()
        readyWatch = nil
        state = state.after(event)
        session = nil
    }

    /// The session of the app: the content blocker list, the proxy hole and the relay's files of the app. `nil` when a gate of the session is unmet.
    static func makeRealSession(onWord: @escaping @MainActor (PageRelayWord) -> Void, onHang: @escaping @MainActor () -> Void) async -> (any PageSessioning)? {
        let hole = await PageProxyHole.open()
        return PageSession(rules: await PageRuleStore.list(), files: PageRelayFiles.bundled(), proxy: hole, onWord: onWord, onHang: { onHang() })
    }
}
#endif
