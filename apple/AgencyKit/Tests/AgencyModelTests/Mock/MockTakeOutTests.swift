@testable import AgencyModel
import Foundation
import Testing

@Suite("The take-out of a mock's page")
struct MockTakeOutTests {
    private struct Broken: Error {}

    /// A pass that removes `<x>` and writes `<ok>`, and so changes nothing the second time.
    private let settles: @Sendable (String) async throws -> String = { $0.replacingOccurrences(of: "<x>", with: "") + ($0.hasSuffix("<ok>") ? "" : "<ok>") }

    @Test("the page is taken through passes until one changes nothing, and that is what is drawn")
    func reachesAFixedPoint() async {
        let page = await MockTakeOut.run("<x>a", pass: settles)
        #expect(page == "a<ok>")
    }

    @Test("a pass that fails gives no page")
    func failure() async {
        let page = await MockTakeOut.run("a", pass: { _ in throw Broken() })
        #expect(page == nil)
        let later = await MockTakeOut.run("a", pass: { text in
            if text == "a" { return "b" }
            throw Broken()
        })
        #expect(later == nil, "a pass that fails after one that worked is a failure too")
    }

    @Test("a page the passes keep changing is not drawn, after three passes")
    func noFixedPoint() async {
        let count = Counter()
        let page = await MockTakeOut.run("a", pass: { text in
            await count.add()
            return text + "+"
        })
        #expect(page == nil)
        #expect(await count.value == MockSandbox.maxPasses)
        #expect(MockSandbox.maxPasses == 3, "the number every client has")
    }

    @Test("a page that a third pass leaves as it is is drawn, and one the third still changes is not")
    func theCap() async {
        func settling(after changes: Int) -> @Sendable (String) async throws -> String {
            { text in text.count < changes ? text + "+" : text }
        }
        // Pass n changes the page while it has fewer characters than `changes`; the pass after the last change sees nothing to take out.
        let one = await MockTakeOut.run("", pass: settling(after: 1))
        #expect(one == "+", "the first pass changes it and the second leaves it")
        let two = await MockTakeOut.run("", pass: settling(after: 2))
        #expect(two == "++", "two passes change it and the third leaves it")
        let three = await MockTakeOut.run("", pass: settling(after: 3))
        #expect(three == nil, "the third still changes it: the fallback")
    }

    @Test("a pass that takes too long gives no page, and is told to stop")
    func timeout() async {
        let stopped = Flag()
        // The pass would answer after twenty seconds, long past anything a busy runner can delay the time-out by: a time-out that does not come gives the page, and one that does not
        // stop the pass leaves it running. No bound on how long the run took is read: that depends on the runner, and the page and the flag do not.
        let page = await MockTakeOut.run("a", timeout: .milliseconds(100), pass: { text in
            try await withTaskCancellationHandler {
                try await Task.sleep(for: .seconds(20))
                return text
            } onCancel: {
                stopped.set()
            }
        })
        #expect(page == nil, "the time was up before the pass answered")
        #expect(stopped.isSet, "the pass was told to stop, not waited for")
        #expect(MockSandbox.takeOutTimeout == .seconds(5))
    }

    @Test("a pass that answers in time is not cut off by the time that is left")
    func inTime() async {
        let page = await MockTakeOut.run("a", timeout: .seconds(10), pass: { text in
            try await Task.sleep(for: .milliseconds(10))
            return text
        })
        #expect(page == "a")
    }
}

private final class Flag: @unchecked Sendable {
    private let lock = NSLock()
    private var value = false
    func set() { lock.lock(); value = true; lock.unlock() }
    var isSet: Bool { lock.lock(); defer { lock.unlock() }; return value }
}

private actor Counter {
    private(set) var value = 0
    func add() { value += 1 }
}
