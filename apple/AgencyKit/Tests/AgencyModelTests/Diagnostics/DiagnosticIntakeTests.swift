import AgencyAPI
import Foundation
import Testing
@testable import AgencyModel

private actor Taking: DiagnosticSending {
    private(set) var reports: [DiagnosticReport] = []

    func reportDiagnostics(_ report: DiagnosticReport) async throws -> DiagnosticAnswer {
        reports.append(report)
        return DiagnosticAnswer(accepted: report.payloads.count, duplicates: 0, dropped: 0)
    }
}

private let now = Date(timeIntervalSince1970: 1_796_400_000)

private func input(_ signal: Int) -> DiagnosticInput {
    DiagnosticInput(
        kind: .crash, app: AppBuild(version: "0.5.0", build: "412"), os: "iOS 26.1", from: now.addingTimeInterval(-70), to: now.addingTimeInterval(-60), signal: signal,
        frames: []
    )
}

/// Lets what a task that was started has done, done.
@MainActor
private func settle(_ sender: Taking, reports expected: Int) async {
    for _ in 0..<200 where await sender.reports.count < expected { try? await Task.sleep(for: .milliseconds(10)) }
}

@MainActor
@Suite("Where what MetricKit says goes")
struct DiagnosticIntakeTests {
    private func reporter(_ sender: Taking = Taking(), standing: Standing = .member) -> DiagnosticReporter {
        DiagnosticReporter(sender: sender, storage: MemoryDiagnosticStorage(), client: .ios, deviceClass: .iPhone, standing: { standing }, now: { now })
    }

    @Test("what comes before a reporter is attached waits, and goes to the reporter when it is attached")
    func waitsForAReporter() async {
        let intake = DiagnosticIntake()
        intake.take([input(1), input(2)])
        #expect(intake.waitingCount == 2)
        let sender = Taking()
        let attached = reporter(sender)
        intake.attach(attached)
        await settle(sender, reports: 1)
        #expect(intake.waitingCount == 0 && attached.entries.isEmpty)
        #expect(await sender.reports.first?.payloads.map(\.signal) == [1, 2])
    }

    @Test("what comes with a reporter attached goes to it")
    func toTheReporter() async {
        let intake = DiagnosticIntake()
        let sender = Taking()
        let attached = reporter(sender)
        intake.attach(attached)
        intake.take([input(3)])
        await settle(sender, reports: 1)
        #expect(await sender.reports.first?.payloads.map(\.signal) == [3] && intake.waitingCount == 0)
    }

    @Test("a reporter that is attached later takes the place of the one before: a payload is reported by one node only")
    func oneNodeOnly() async {
        let intake = DiagnosticIntake()
        let (firstSender, secondSender) = (Taking(), Taking())
        let (first, second) = (reporter(firstSender), reporter(secondSender))
        intake.attach(first)
        intake.attach(second)
        intake.take([input(4)])
        await settle(secondSender, reports: 1)
        #expect(await secondSender.reports.count == 1)
        #expect(await firstSender.reports.isEmpty && first.entries.isEmpty, "the node that was open before is not told")
    }

    @Test("when the reporter is gone, what comes waits again")
    func reporterGone() async {
        let intake = DiagnosticIntake()
        var attached: DiagnosticReporter? = reporter()
        intake.attach(attached!)
        attached = nil
        intake.take([input(5)])
        #expect(intake.waitingCount == 1)
    }

    @Test("no more than 100 wait, and the oldest go first")
    func cap() async {
        let intake = DiagnosticIntake()
        intake.take((1...150).map(input))
        #expect(intake.waitingCount == DiagnosticIntake.maxWaiting)
        let sender = Taking()
        intake.attach(reporter(sender))
        await settle(sender, reports: 1)
        let sent = await sender.reports.flatMap(\.payloads).compactMap(\.signal)
        #expect(sent == Array(131...150), "the reporter keeps the newest \(DiagnosticReporter.maxWaiting) of the \(DiagnosticIntake.maxWaiting) that waited")
    }

    @Test("nothing given is nothing kept")
    func empty() {
        let intake = DiagnosticIntake()
        intake.take([])
        #expect(intake.waitingCount == 0)
    }

    @Test("a payload that the system gives again is kept once")
    func again() async {
        let sender = Taking()
        let storage = MemoryDiagnosticStorage()
        let attached = DiagnosticReporter(sender: sender, storage: storage, client: .ios, deviceClass: .iPhone, standing: { .loading }, now: { now })
        await attached.receive([input(6), input(6)])
        await attached.receive([input(6)])
        #expect(attached.entries.count == 1 && storage.entries.count == 1, "kept while the viewer is not known")
    }
}
