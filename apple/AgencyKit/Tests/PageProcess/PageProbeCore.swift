import Foundation
import WebKit

/// What the process probe does in either host (agency#4111): makes the page's real session, gives it a page that hangs, and says by `MARK` lines on standard output what it has done, so that a script on the host
/// can watch the page's own web process from outside. `keep` holds the view to the end, as the control that the script can see the process while the view lives; `release` ends the page the way a screen does
/// when it closes, and the script then reads whether the process is gone. The probe reads nothing of the process: it can not tell itself whether it ended.
enum PageProbeCore {
    // The pages loop through `eval`: the relay stops a loop of the page's own code after 3 s, and code made at run time is the hang that only the watch ends.
    private static let hangingPage = "<script>setTimeout(function(){ eval('for (;;) {}') }, 300);</script><p>page</p>"
    private static let loadingHangPage = "<script>eval('for (;;) {}')</script><p>page</p>"

    private final class Told: @unchecked Sendable {
        private let lock = NSLock()
        private var isTold = false

        func set() { lock.withLock { isTold = true } }
        var value: Bool { lock.withLock { isTold } }
    }

    private final class Words: @unchecked Sendable {
        private let lock = NSLock()
        private var heard: [String] = []

        func add(_ word: String) { lock.withLock { heard.append(word) } }
        func has(_ word: String) -> Bool { lock.withLock { heard.contains(word) } }
    }

    /// The seconds of the machine's clock, which the simulator and the host share: Python's `time.monotonic()` reads the same one on a Mac.
    private static func now() -> Double { Double(clock_gettime_nsec_np(CLOCK_UPTIME_RAW)) / 1_000_000_000 }

    /// Says a mark and when it was reached, so that the host can tell a reading in time from one a busy runner made late.
    private static func mark(_ text: String, at seconds: Double = now()) {
        print("MARK", text, String(format: "%.3f", seconds))
        fflush(stdout)
    }

    private static func fail(_ reason: String) -> Never {
        print("FAIL", reason)
        fflush(stdout)
        exit(1)
    }

    /// The relay's two files, read from the web client's directory the page relay lives in.
    private static func relayFiles(in directory: String) -> PageRelayFiles? {
        let names = ["/frame/page.html": "page.html", "/frame/page.js": "page.js"]
        var contents: [String: Data] = [:]
        for (path, name) in names {
            guard let data = FileManager.default.contents(atPath: directory + "/" + name) else { return nil }
            contents[path] = data
        }
        return PageRelayFiles(contents: contents)
    }

    /// `watch` and `watch-loading` leave the ending to the hang watch of the session, for a page that hangs after it is drawn and one that hangs while it loads, and say `told` when the watch has told;
    /// `release-long` waits 40 s after the release; `release-close` also closes the host's window; `release-blank-wait` loads about:blank first and waits for it to finish (up to 5 s) before the release.
    static let modes = ["keep", "release", "release-long", "release-close", "release-blank-wait", "watch", "watch-loading"]

    /// Seconds from the first reading to the release: longer than the script's search for the page's process (scripts/ci/page_process.py binds the two), so that the release is read while it is new.
    static let secondsBeforeRelease = 15

    /// Seconds the probe keeps running after the release: longer than the script's window to see the process gone, since a process can end with the probe.
    static let secondsAfterRelease = 6

    /// Seconds the control holds the view after its last reading, before the probe ends (scripts/ci/page_process.py binds it: a reading after them says nothing).
    static let secondsAfterLastLook = 2

    /// Seconds from the page's delivery to the first reading in the `watch` modes, and the limits the watch is given there: longer than that time plus the script's search for the page's process (scripts/ci/page_process.py
    /// binds the three), so that the search is over before the watch tells and ends the process. The watch's own limits are the ones the tests of the watch give it.
    static let secondsBeforeLookInWatch = 3
    static let secondsToTell = 20

    /// What the host does to close its window, for the modes that close it.
    @MainActor
    static var closeHost: (@MainActor () -> Void)?

    @MainActor
    static func run(arguments: [String], place: @MainActor (WKWebView) -> Void) async {
        guard arguments.count >= 3, modes.contains(arguments[1]) else { fail("usage: probe <\(modes.joined(separator: "|"))> <relay directory>") }
        let mode = arguments[1]
        guard let files = relayFiles(in: arguments[2]) else { fail("the relay's files are not in \(arguments[2])") }
        guard let hole = await PageProxyHole.open() else { fail("the proxy hole did not open") }
        let words = Words()
        let told = Told()
        guard let session = PageSession(rules: await PageRuleStore.list(), files: files, proxy: hole, onWord: { words.add($0.rawValue) }, onHang: {
            told.set()
            mark("told")
        }, watchLimits: PageHangWatch.Limits(toDraw: mode.hasPrefix("watch") ? TimeInterval(secondsToTell) : 3_600, beatGap: mode.hasPrefix("watch") ? TimeInterval(secondsToTell) : 3_600)) else { fail("no session") }
        guard show(session, in: place) else { fail("the session has no view") }
        session.loadRelay()
        for _ in 0..<1200 where !words.has("agency-page-ready") { try? await Task.sleep(for: .milliseconds(100)) }
        guard words.has("agency-page-ready") else { fail("the relay did not say ready") }
        session.deliver(html: mode == "watch-loading" ? loadingHangPage : hangingPage, fallback: "fallback", scripts: true)
        mark("loaded")
        if mode.hasPrefix("watch") {
            await waitForTheWatch(told)
        } else {
            await schedule(mode: mode, session: session)
        }
        _ = hole
        exit(0)
    }

    /// Gives the host the view and keeps no reference to it here: the view is held by the host's window and the session only, so that the release is the one that lets the process go.
    @MainActor
    private static func show(_ session: PageSession, in place: @MainActor (WKWebView) -> Void) -> Bool {
        guard let view = session.view else { return false }
        place(view)
        return true
    }

    /// The page hangs and nothing here ends it: the watch of the session must tell within the time given, and the script reads the process once it has.
    @MainActor
    private static func waitForTheWatch(_ told: Told) async {
        try? await Task.sleep(for: .seconds(secondsBeforeLookInWatch))
        mark("alive-3s")
        for _ in 0..<(10 * (secondsToTell + 20)) where !told.value { try? await Task.sleep(for: .milliseconds(100)) }
        guard told.value else { fail("the hang watch did not tell within \(secondsToTell + 20) s") }
        try? await Task.sleep(for: .seconds(secondsAfterRelease))
        mark("after-6s")
    }

    /// Loads about:blank in the page's view and waits up to five seconds for the load to finish, and says whether it did.
    @MainActor
    private static func loadBlank(in view: WKWebView?) async {
        guard let view, let url = URL(string: "about:blank") else { return }
        view.navigationDelegate = nil
        view.load(URLRequest(url: url))
        for _ in 0..<50 where view.isLoading { try? await Task.sleep(for: .milliseconds(100)) }
        print(view.isLoading ? "NOTE about:blank did not finish within 5 s" : "NOTE about:blank finished")
    }

    @MainActor
    private static func schedule(mode: String, session: PageSession) async {
        try? await Task.sleep(for: .seconds(5))
        mark("alive-5s")
        if mode == "keep" {
            try? await Task.sleep(for: .seconds(10))
            mark("alive-15s")
            try? await Task.sleep(for: .seconds(secondsAfterLastLook))
            return
        }
        try? await Task.sleep(for: .seconds(secondsBeforeRelease - 1))
        mark("releasing")
        try? await Task.sleep(for: .seconds(1))
        weak var view = session.view
        if mode == "release-blank-wait" { await loadBlank(in: view) }
        let letGoAt = now()
        view?.removeFromSuperview()
        session.end()
        if mode == "release-close" { closeHost?() }
        mark("released", at: letGoAt)
        try? await Task.sleep(for: .seconds(1))
        print(view == nil ? "NOTE the view is freed 1 s after the release" : "NOTE the view is still held 1 s after the release")
        try? await Task.sleep(for: .seconds(secondsAfterRelease - 1))
        mark("after-6s")
        guard mode != "release" else { return }
        try? await Task.sleep(for: .seconds(14))
        mark("after-20s")
        try? await Task.sleep(for: .seconds(20))
        mark("after-40s")
    }
}
