#if canImport(WebKit) && canImport(SwiftUI)
import Foundation
import Testing
import WebKit
@testable import AgencyUI

/// The relay's words reach the app only from the relay's own window, and only the four, with the real relay in a real web view (agency#4111): a page that says every word from its frame is heard by nobody.
/// A hung page, with the call that gave it pending, does not keep its view alive. What does not hold: nothing ends the hung page's process (see `hungPageProcessEnds`).
@MainActor
@Suite("The page's words arrive from the relay's window, four of them", .serialized)
struct PageAdapterTests {
    final class Words: @unchecked Sendable {
        private let lock = NSLock()
        private var seen: [PageRelayWord] = []
        func add(_ word: PageRelayWord) { lock.withLock { seen.append(word) } }
        var all: [PageRelayWord] { lock.withLock { seen } }
        func count(_ word: PageRelayWord) -> Int { all.filter { $0 == word }.count }
    }

    final class Told: @unchecked Sendable {
        private let lock = NSLock()
        private var seen: [PageDelegate.Event] = []
        func add(_ event: PageDelegate.Event) { lock.withLock { seen.append(event) } }
        var all: [PageDelegate.Event] { lock.withLock { seen } }
    }

    final class Weak<T: AnyObject> {
        weak var value: T?
        init(_ value: T) { self.value = value }
    }

    private func relay(onWord: @escaping @MainActor (PageRelayWord) -> Void, onEvent: @escaping (PageDelegate.Event) -> Void = { _ in }) async throws -> PageSession {
        let files = try #require(PageRelayFiles.bundled())
        let session = try #require(PageSession(rules: await PageRuleStore.list(), files: files, proxy: await PageProxyHole.open(), onWord: onWord, onEvent: onEvent))
        PageHostWindow.show(session.view)
        session.loadRelay()
        return session
    }

    /// Returns as soon as `isDone` holds; the limit is only for a page that never answers, and is long because a simulator under load takes a minute for a first load.
    private func wait(until isDone: () -> Bool, seconds: Int = 240) async throws {
        for _ in 0..<(seconds * 10) where !isDone() { try await Task.sleep(for: .milliseconds(100)) }
    }

    @Test("the relay says ready, then drawn once it has drawn the page")
    func readyThenDrawn() async throws {
        let words = Words()
        let session = try await relay { words.add($0) }
        try await wait { words.count(.ready) == 1 }
        session.deliver(html: "<p>hello</p>", fallback: "fallback", scripts: false)
        try await wait { words.count(.drawn) == 1 }
        #expect(words.count(.ready) == 1 && words.count(.drawn) == 1)
        PageHostWindow.hide(session.view)
        session.end()
    }

    /// The forging page says every word from its frame, then asks its frame to reload. The delegate refuses that navigation and tells it, so that the refusal arriving shows the page's script ran to its end; a
    /// word of the page's that was heard would make one of the counts of `ready`, `drawn` and `moved` more than the relay's own.
    @Test("a page that says every word from its frame, and then reloads, is not heard: ready and drawn are said once by the relay, moved never, and the reload is refused")
    func forgedWordsAreNotHeard() async throws {
        let words = Words()
        let told = Told()
        let session = try await relay(onWord: { words.add($0) }, onEvent: { told.add($0) })
        try await wait { words.count(.ready) == 1 }
        let forge = """
        <script>if (!window.name) { window.name = 'said'; ['agency-page-ready','agency-page-drawn','agency-page-beat','agency-page-moved','agency-page-places []','agency-page-recommends x','agency-page-pick-ended'].forEach(function (word) { parent.postMessage(word, '*'); top.postMessage(word, '*') }); location.reload() }</script><p>forged</p>
        """
        session.deliver(html: forge, fallback: "fallback", scripts: true)
        try await wait { told.all.contains(.navigationRefused) }
        #expect(told.all == [.navigationRefused], "the forging page ran to its end and asked to reload: told \(told.all)")
        try await Task.sleep(for: .seconds(3))
        #expect(words.count(.ready) == 1 && words.count(.drawn) == 1 && words.count(.moved) == 0, "heard: \(words.all.map(\.rawValue))")
        PageHostWindow.hide(session.view)
        session.end()
    }

    // The hung pages below loop through `eval`: the relay stops a loop of the page's own code after 3 s, and code made at run time is the hang that only the watch ends.
    @Test("a hung page with the call that gave it still pending does not keep its view alive")
    func hungPageViewIsReleased() async throws {
        let words = Words()
        let session = try await relay { words.add($0) }
        let held = try #require(session.view.map { Weak($0) })
        try await wait { words.count(.ready) == 1 }
        session.deliver(html: "<script>eval('for (;;) {}')</script>", fallback: "fallback", scripts: true)
        try await Task.sleep(for: .seconds(2))
        PageHostWindow.hide(session.view)
        session.end()
        try await wait { held.value == nil }
        #expect(held.value == nil)
    }

    /// The page's process is the one thing a session cannot end: the first run of this on macOS 26.2 showed it alive after every public way of letting the page go. A known issue, so that it is read when
    /// WebKit gives a way (the test then fails as a known issue that did not happen) and the owner's decision on scripts for a hung page can be looked at again.
    @Test("a hung page's web process is gone soon after the page ends (it is not: known)")
    func hungPageProcessEnds() async throws {
        #if os(macOS)
        let before = PageProcesses.webContent()
        let words = Words()
        let session = try await relay { words.add($0) }
        try await wait { words.count(.ready) == 1 }
        session.deliver(html: "<script>eval('for (;;) {}')</script>", fallback: "fallback", scripts: true)
        try await Task.sleep(for: .seconds(2))
        let mine = PageProcesses.webContent().subtracting(before)
        PageHostWindow.hide(session.view)
        session.end()
        try await Task.sleep(for: .seconds(20))
        let isGone = mine.isDisjoint(with: PageProcesses.webContent())
        PageProcesses.endLeftovers(mine)
        withKnownIssue("no public way ends the process of a page that hangs") { #expect(isGone, "web processes of the page: \(mine.sorted())") }
        #endif
    }
}

/// The web content processes of this machine (macOS), and the end of the ones this test started.
enum PageProcesses {
    static func webContent() -> Set<Int32> {
        #if os(macOS)
        let task = Process()
        task.executableURL = URL(fileURLWithPath: "/bin/ps")
        task.arguments = ["-axo", "pid=,command="]
        let pipe = Pipe()
        task.standardOutput = pipe
        guard (try? task.run()) != nil else { return [] }
        let data = pipe.fileHandleForReading.readDataToEndOfFile()
        task.waitUntilExit()
        let lines = String(decoding: data, as: UTF8.self).split(separator: "\n").filter { $0.contains("WebKit.WebContent") }
        return Set(lines.compactMap { $0.split(separator: " ").first.flatMap { Int32($0) } })
        #else
        return []
        #endif
    }

    /// Ends the web processes that appeared while a hung page ran, by their ids, and only on CI: another test's page, or a person's browser tab, may have started one of them in the same moments, and on
    /// a machine that is not a runner nothing here ends a process. A leftover is still recorded by the test that calls this; the processes of a test run end with it.
    static func endLeftovers(_ mine: Set<Int32>) {
        #if os(macOS)
        guard ProcessInfo.processInfo.environment["CI"] == "true" else { return }
        for pid in mine { kill(pid, SIGKILL) }
        #endif
    }
}
#endif
