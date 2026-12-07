import AgencyAPI
import AgencyKit
import Foundation
import Testing
@testable import AgencyModel

/// Takes the reports and answers as told; remembers what it was given.
private actor Sender: DiagnosticSending {
    private(set) var reports: [DiagnosticReport] = []
    private var failures: [any Error] = []

    /// The next calls fail, in this order; then they succeed.
    func fail(with errors: [any Error]) { failures = errors }
    func reportDiagnostics(_ report: DiagnosticReport) async throws -> DiagnosticAnswer {
        reports.append(report)
        if !failures.isEmpty { throw failures.removeFirst() }
        return DiagnosticAnswer(accepted: report.payloads.count, duplicates: 0, dropped: 0)
    }
}

@MainActor
private final class Scene {
    final class Clock: @unchecked Sendable {
        private let lock = NSLock()
        private var value = Date(timeIntervalSince1970: 1_796_400_000)
        var now: Date { lock.withLock { value } }
        func advance(_ seconds: TimeInterval) { lock.withLock { value = value.addingTimeInterval(seconds) } }
    }

    let sender = Sender()
    let storage: MemoryDiagnosticStorage
    let clock = Clock()
    var standing: Standing = .member
    private(set) var reporter: DiagnosticReporter!

    init(kept: [DiagnosticEntry] = [], client: DiagnosticClient = .ios, deviceClass: DeviceClass = .iPhone) {
        storage = MemoryDiagnosticStorage(kept)
        let clock = clock
        reporter = DiagnosticReporter(
            sender: sender, storage: storage, client: client, deviceClass: deviceClass, standing: { [unowned self] in standing }, now: { clock.now }
        )
    }

    func input(_ number: Int = 1, build: String = "412", at ago: TimeInterval = 60) -> DiagnosticInput {
        let end = clock.now.addingTimeInterval(-ago)
        return DiagnosticInput(
            kind: .crash, app: AppBuild(version: "0.5.0", build: build), os: "iOS 26.1", from: end.addingTimeInterval(-5), to: end, signal: number,
            frames: [DiagnosticInput.Frame(binary: "AgencyKit", uuid: "5B1E6C4A-2D3F-4A7B-9C8D-0E1F2A3B4C5D", offset: number, address: 4_295_000_000)]
        )
    }

    func inputs(_ count: Int) -> [DiagnosticInput] { (1...count).map { input($0) } }
    func signals(_ entries: [DiagnosticEntry]) -> [Int] { entries.compactMap(\.payload.signal) }
}

@MainActor
@Suite("The reporter of crashes and hangs")
struct DiagnosticReporterTests {
    @Test("what MetricKit gave is sent to the node as one report with the app's identity, and leaves the device when the node has taken it")
    func sent() async {
        let scene = Scene()
        await scene.reporter.receive(scene.inputs(3))
        let reports = await scene.sender.reports
        #expect(reports.count == 1 && reports[0].payloads.count == 3 && reports[0].client == .ios && reports[0].deviceClass == .iPhone)
        #expect(reports[0].app == AppBuild(version: "0.5.0", build: "412") && reports[0].os == "iOS 26.1")
        #expect(scene.reporter.entries.isEmpty && scene.storage.entries.isEmpty)
    }

    @Test("the Mac says it is the Mac")
    func mac() async {
        let scene = Scene(client: .mac, deviceClass: .Mac)
        await scene.reporter.receive(scene.inputs(1))
        let reports = await scene.sender.reports
        #expect(reports.first?.client == .mac && reports.first?.deviceClass == .Mac)
    }

    @Test("with no answer, what waits stays on the device, in the file too, and goes at the next time")
    func offline() async {
        let scene = Scene()
        await scene.sender.fail(with: [URLError(.notConnectedToInternet)])
        await scene.reporter.receive(scene.inputs(2))
        #expect(scene.signals(scene.reporter.entries) == [1, 2] && scene.signals(scene.storage.entries) == [1, 2])
        await scene.reporter.send()
        #expect(scene.reporter.entries.isEmpty && scene.storage.entries.isEmpty)
        #expect(await scene.sender.reports.count == 2)
    }

    @Test("what waited in the file when the app started is sent, and a node that is down for a while does not lose it")
    func fromTheFile() async {
        let first = Scene()
        await first.sender.fail(with: [NodeError.http(status: 503, message: nil)])
        await first.reporter.receive(first.inputs(2))
        let again = Scene(kept: first.storage.entries)
        await again.reporter.send()
        #expect(await again.sender.reports.first?.payloads.count == 2 && again.storage.entries.isEmpty)
    }

    @Test("no more than 20 wait, and the oldest go first")
    func cap() async {
        let scene = Scene()
        await scene.sender.fail(with: [NodeError.http(status: 503, message: nil)])
        await scene.reporter.receive(scene.inputs(20))
        #expect(scene.reporter.entries.count == 20)
        await scene.sender.fail(with: [NodeError.http(status: 503, message: nil)])
        await scene.reporter.receive([scene.input(21)])
        #expect(scene.signals(scene.reporter.entries) == Array(2...21))
        #expect(scene.signals(scene.storage.entries) == Array(2...21))
    }

    @Test("a report the node refuses for good (400) is dropped, and what follows is sent")
    func refused() async {
        let scene = Scene()
        await scene.sender.fail(with: [NodeError.http(status: 400, message: "not the shape")])
        await scene.reporter.receive([scene.input(1), scene.input(2, build: "413")])
        let reports = await scene.sender.reports
        #expect(reports.count == 2 && reports[1].app.build == "413", "the first report was refused and the second still went")
        #expect(scene.reporter.entries.isEmpty)
    }

    @Test("payloads of two builds go in two reports, each under its own build, and in order")
    func identities() async {
        let scene = Scene()
        await scene.reporter.receive([scene.input(1, build: "411"), scene.input(2, build: "411"), scene.input(3, build: "412")])
        let reports = await scene.sender.reports
        #expect(reports.map(\.app.build) == ["411", "412"] && reports.map(\.payloads.count) == [2, 1])
    }

    @Test("a report that is over the node's size (413) is cut in half until it goes, and one payload alone that is over is dropped")
    func tooLarge() async {
        let scene = Scene()
        let tooLarge = NodeError.http(status: 413, message: nil)
        await scene.sender.fail(with: [tooLarge, tooLarge])
        await scene.reporter.receive(scene.inputs(8))
        let sizes = await scene.sender.reports.map(\.payloads.count)
        #expect(sizes == [8, 4, 2, 6], "8 is over, 4 is over, 2 goes, and the 6 that are left go together")
        #expect(scene.reporter.entries.isEmpty)
        let single = Scene()
        await single.sender.fail(with: [tooLarge])
        await single.reporter.receive(single.inputs(1))
        #expect(single.reporter.entries.isEmpty, "one payload that alone is over is dropped, not sent again")
        #expect(await single.sender.reports.count == 1)
    }

    @Test("when the node is busy and says for how long (429), nothing is sent before that, and then what waits goes")
    func busy() async {
        let scene = Scene()
        await scene.sender.fail(with: [NodeError.busy(status: 429, message: nil, retryAfter: 600)])
        await scene.reporter.receive(scene.inputs(2))
        #expect(scene.reporter.entries.count == 2)
        scene.clock.advance(599)
        await scene.reporter.send()
        #expect(await scene.sender.reports.count == 1 && scene.reporter.entries.count == 2)
        scene.clock.advance(1)
        await scene.reporter.send()
        #expect(await scene.sender.reports.count == 2 && scene.reporter.entries.isEmpty)
    }

    @Test("a wait of more than a day is a day")
    func longestWait() async {
        let scene = Scene()
        await scene.sender.fail(with: [NodeError.busy(status: 429, message: nil, retryAfter: 10_000_000)])
        await scene.reporter.receive([scene.input(1, at: 60)])
        scene.clock.advance(86_399)
        await scene.reporter.send()
        #expect(await scene.sender.reports.count == 1)
        scene.clock.advance(1)
        await scene.reporter.send()
        #expect(await scene.sender.reports.count == 2)
    }

    @Test("a node that does not take reports from this app (not the owner, no route) ends reporting for the session, and what waits is kept", arguments: [403, 404, 405])
    func stopped(status: Int) async {
        let scene = Scene()
        await scene.sender.fail(with: [NodeError.http(status: status, message: nil)])
        await scene.reporter.receive(scene.inputs(2))
        #expect(scene.reporter.isStopped && scene.reporter.entries.count == 2)
        await scene.reporter.receive([scene.input(3)])
        await scene.reporter.send()
        #expect(await scene.sender.reports.count == 1, "nothing more is sent in this session")
        #expect(scene.signals(scene.storage.entries) == [1, 2, 3])
    }

    @Test("a guest keeps and sends nothing, and what was kept before is let go")
    func guest() async {
        let scene = Scene()
        await scene.sender.fail(with: [NodeError.http(status: 503, message: nil)])
        await scene.reporter.receive(scene.inputs(2))
        scene.standing = .guest(GuestRef(member: "erin", org: "acme"))
        await scene.reporter.receive([scene.input(3)])
        let sent = await scene.sender.reports.count
        #expect(scene.reporter.entries.isEmpty && scene.storage.entries.isEmpty && sent == 1)
    }

    @Test("until the node has said who the viewer is, what comes waits, and goes once it is the owner", arguments: [Standing.loading, .unknown])
    func notKnownYet(standing: Standing) async {
        let scene = Scene()
        scene.standing = standing
        await scene.reporter.receive(scene.inputs(2))
        #expect(await scene.sender.reports.isEmpty && scene.reporter.entries.count == 2)
        scene.standing = .member
        await scene.reporter.send()
        #expect(await scene.sender.reports.count == 1 && scene.reporter.entries.isEmpty)
    }

    @Test("what the node would drop is not kept: a span that ended too long ago, one with a bad label")
    func notKept() async {
        let scene = Scene()
        await scene.sender.fail(with: [NodeError.http(status: 503, message: nil)])
        await scene.reporter.receive([scene.input(1, at: 91 * 86_400), scene.input(2)])
        #expect(scene.signals(scene.reporter.entries) == [2])
    }

    @Test("what waited past 90 days is dropped before the next try, and a label the node refuses is not sent")
    func staleAndBad() async {
        let scene = Scene()
        await scene.sender.fail(with: [NodeError.http(status: 503, message: nil)])
        await scene.reporter.receive([scene.input(1, at: 89 * 86_400), scene.input(2)])
        scene.clock.advance(2 * 86_400)
        let bad = DiagnosticEntry(app: AppBuild(version: "", build: "1"), os: "iOS", payload: scene.reporter.entries[1].payload)
        let again = Scene(kept: scene.reporter.entries + [bad])
        again.clock.advance(2 * 86_400)
        await again.reporter.send()
        let reports = await again.sender.reports
        #expect(reports.count == 1 && reports[0].payloads.map(\.signal) == [2], "the old one and the one with a bad label are not sent")
        #expect(again.reporter.entries.isEmpty)
    }

    @Test("a file that cannot be written does not stop the report")
    func storageFails() async {
        let scene = Scene()
        scene.storage.failsToWrite = true
        await scene.reporter.receive(scene.inputs(2))
        #expect(await scene.sender.reports.first?.payloads.count == 2 && scene.reporter.entries.isEmpty)
    }

    @Test("nothing to send sends nothing")
    func empty() async {
        let scene = Scene()
        await scene.reporter.send()
        await scene.reporter.receive([])
        #expect(await scene.sender.reports.isEmpty)
    }
}
