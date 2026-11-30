@testable import AgencyModel
import Foundation
import Testing

/// What a run lets go of, and when: the platform is faked, so that every way a run can end is run here and not only read in the source of the app.
@Suite("SpeechRunController")
struct SpeechRunControllerTests {
    /// One run of the fake platform: what was let go, and how often.
    private final class FakeRun: SpeechPlatformRun, @unchecked Sendable {
        private let lock = NSLock()
        private var _stopped = 0
        private var _cancelled = 0
        var stopped: Int { lock.withLock { _stopped } }
        var cancelled: Int { lock.withLock { _cancelled } }
        func stopListening() { lock.withLock { _stopped += 1 } }
        func cancel() { lock.withLock { _cancelled += 1 } }
    }

    private final class FakePlatform: SpeechPlatform, @unchecked Sendable {
        private let lock = NSLock()
        var place: SpeechAvailability
        var startFails = false
        /// A report to make from inside `start`, as a recognizer that fails at once does.
        var reportsWhileStarting: SpeechReport?
        private var _starts: [(language: SpeechLanguage, onDevice: Bool)] = []
        private var _runs: [FakeRun] = []
        private var _reports: [@Sendable (SpeechReport) -> Void] = []

        init(place: SpeechAvailability = .onDevice) { self.place = place }
        var starts: [(language: SpeechLanguage, onDevice: Bool)] { lock.withLock { _starts } }
        var runs: [FakeRun] { lock.withLock { _runs } }

        func permission() async -> SpeechPermission { .granted }
        func availability(of language: SpeechLanguage) -> SpeechAvailability { place }

        func start(language: SpeechLanguage, onDevice: Bool, report: @escaping @Sendable (SpeechReport) -> Void) throws -> any SpeechPlatformRun {
            lock.withLock { _starts.append((language, onDevice)) }
            if startFails { throw NSError(domain: "fake", code: 1) }
            let run = FakeRun()
            lock.withLock { _runs.append(run); _reports.append(report) }
            if let reportsWhileStarting { report(reportsWhileStarting) }
            return run
        }

        /// What the recognizer of the `index`-th run reports.
        func report(_ report: SpeechReport, run index: Int = 0) { (lock.withLock { _reports[index] })(report) }
    }

    /// The delays asked for, run by hand.
    private final class Delays: @unchecked Sendable {
        private let lock = NSLock()
        private var _pending: [(delay: TimeInterval, work: @Sendable () -> Void)] = []
        var delays: [TimeInterval] { lock.withLock { _pending.map(\.delay) } }
        func schedule(_ delay: TimeInterval, _ work: @escaping @Sendable () -> Void) { lock.withLock { _pending.append((delay, work)) } }
        func fire(_ index: Int) { (lock.withLock { _pending[index].work })() }
    }

    private func make(_ platform: FakePlatform, delays: Delays = Delays()) -> (SpeechRunController, Delays) {
        (SpeechRunController(platform: platform, grace: 3, after: { delays.schedule($0, $1) }), delays)
    }

    /// Reads a stream to its end.
    private func events(of stream: AsyncStream<SpeechEvent>) async -> [SpeechEvent] {
        var all: [SpeechEvent] = []
        for await event in stream { all.append(event) }
        return all
    }

    @Test("a language heard on the device is asked to be on the device; the servers only with the owner's word; and where neither is allowed nothing is heard")
    func whereItIsHeard() async {
        let device = FakePlatform(place: .onDevice)
        let (onDevice, _) = make(device)
        _ = onDevice.listen(in: .japanese, mayUseServers: false)
        _ = onDevice.listen(in: .english, mayUseServers: true)
        #expect(device.starts.map(\.onDevice) == [true, true], "on the device where the language allows, whatever the owner accepted")

        let remote = FakePlatform(place: .viaServers)
        let (viaServers, _) = make(remote)
        let refused = await events(of: viaServers.listen(in: .japanese, mayUseServers: false))
        #expect(refused == [.failed(.other), .ended] && remote.starts.isEmpty, "no silent fallback to the servers: the audio is not heard")
        _ = viaServers.listen(in: .japanese, mayUseServers: true)
        #expect(remote.starts.map(\.onDevice) == [false], "the servers, once the owner said yes")

        let none = FakePlatform(place: .unavailable(.languageNotSupported))
        let (unavailable, _) = make(none)
        let unheard = await events(of: unavailable.listen(in: .japanese, mayUseServers: true))
        #expect(unheard == [.failed(.other), .ended] && none.starts.isEmpty)
    }

    @Test("a start that fails lets go of nothing it did not start, says so, and ends")
    func failedStart() async {
        let platform = FakePlatform()
        platform.startFails = true
        let (controller, _) = make(platform)
        let all = await events(of: controller.listen(in: .japanese, mayUseServers: false))
        #expect(all == [.failed(.other), .ended] && platform.runs.isEmpty)
        platform.startFails = false
        let next = controller.listen(in: .japanese, mayUseServers: false)
        #expect(platform.runs.count == 1, "a later listen is not held up by the failed one")
        _ = next
    }

    @Test("a run that fails while it starts is let go at once, in the end, and ends with the failure")
    func failsWhileStarting() async {
        let platform = FakePlatform()
        platform.reportsWhileStarting = .failed(.other)
        let (controller, _) = make(platform)
        let all = await events(of: controller.listen(in: .japanese, mayUseServers: false))
        #expect(all == [.failed(.other), .ended])
        #expect(platform.runs[0].stopped >= 1 && platform.runs[0].cancelled >= 1, "what the platform handed over after the run was over is let go")
    }

    @Test("the end of a run, by its final words, lets go of the audio, ends the stream, and nothing the old run says is read after")
    func endOfARun() async {
        let platform = FakePlatform()
        let (controller, _) = make(platform)
        let stream = controller.listen(in: .japanese, mayUseServers: false)
        platform.report(.words("こんにちは", isFinal: false))
        platform.report(.words("こんにちは世界", isFinal: true))
        platform.report(.finished)
        platform.report(.words("late", isFinal: true))
        platform.report(.failed(.other))
        let all = await events(of: stream)
        #expect(all == [.words("こんにちは", isFinal: false), .words("こんにちは世界", isFinal: true), .ended])
        #expect(platform.runs[0].stopped == 1, "the audio was let go once, at the end")
    }

    @Test("a failure of the recognizer on its own is said, the audio is let go and it ends")
    func failure() async {
        let platform = FakePlatform()
        let (controller, _) = make(platform)
        let stream = controller.listen(in: .japanese, mayUseServers: false)
        platform.report(.failed(.noSpeech))
        let all = await events(of: stream)
        #expect(all == [.failed(.noSpeech), .ended] && platform.runs[0].stopped == 1)
    }

    @Test("an interruption (the system taking the audio) ends the run with its words and lets the audio go")
    func interruption() async {
        let platform = FakePlatform()
        let (controller, _) = make(platform)
        let stream = controller.listen(in: .english, mayUseServers: false)
        platform.report(.failed(.interrupted))
        let all = await events(of: stream)
        #expect(all == [.failed(.interrupted), .ended] && platform.runs[0].stopped == 1)
    }

    @Test("stop lets go of the audio at once and asks the recognizer to finish; its final words still come, and then the run ends")
    func stopping() async {
        let platform = FakePlatform()
        let (controller, delays) = make(platform)
        let stream = controller.listen(in: .japanese, mayUseServers: false)
        platform.report(.words("途中", isFinal: false))
        controller.stop()
        #expect(platform.runs[0].stopped == 1 && platform.runs[0].cancelled == 0, "the audio is let go at once, and the recognizer is not given up on yet")
        #expect(delays.delays == [3], "it has three seconds")
        platform.report(.words("途中の言葉", isFinal: true))
        platform.report(.finished)
        let all = await events(of: stream)
        #expect(all == [.words("途中", isFinal: false), .words("途中の言葉", isFinal: true), .ended])
        delays.fire(0)
        #expect(platform.runs[0].cancelled == 0, "the timeout of a run that has ended does nothing")
    }

    @Test("a recognizer that does not answer a stop is given up after the grace, and the run ends")
    func timeout() async {
        let platform = FakePlatform()
        let (controller, delays) = make(platform)
        let stream = controller.listen(in: .japanese, mayUseServers: false)
        controller.stop()
        #expect(platform.runs[0].cancelled == 0)
        delays.fire(0)
        let all = await events(of: stream)
        #expect(all == [.ended] && platform.runs[0].cancelled == 1, "given up, with nothing said")
    }

    @Test("a timeout of an earlier run does not give up a later one")
    func oldTimeout() async {
        let platform = FakePlatform()
        let (controller, delays) = make(platform)
        _ = controller.listen(in: .japanese, mayUseServers: false)
        controller.stop()
        _ = controller.listen(in: .japanese, mayUseServers: false)
        delays.fire(0)
        #expect(platform.runs[1].cancelled == 0 && platform.runs[1].stopped == 0, "the later run is as it was")
    }

    @Test("a new run ends the one that was on, with `.ended`, and what the old one reports after is not the new one's")
    func olderRun() async {
        let platform = FakePlatform()
        let (controller, _) = make(platform)
        let first = controller.listen(in: .japanese, mayUseServers: false)
        let second = controller.listen(in: .japanese, mayUseServers: false)
        #expect(platform.runs[0].cancelled == 1 && platform.runs[0].stopped == 1, "the earlier run was let go")
        #expect(await events(of: first) == [.ended])
        platform.report(.words("old", isFinal: true), run: 0)
        platform.report(.finished, run: 0)
        platform.report(.words("new", isFinal: true), run: 1)
        platform.report(.finished, run: 1)
        #expect(await events(of: second) == [.words("new", isFinal: true), .ended], "the old run's `finished` did not end the new run")
    }

    @Test("leaving ends the run at once without a word of why, lets go of the audio and gives up the recognition; and does nothing when nothing is on")
    func leaving() async {
        let platform = FakePlatform()
        let (controller, _) = make(platform)
        controller.leave()
        let stream = controller.listen(in: .japanese, mayUseServers: false)
        platform.report(.words("so far", isFinal: false))
        controller.leave()
        controller.leave()
        let all = await events(of: stream)
        #expect(all == [.words("so far", isFinal: false), .ended], "no failure is said")
        #expect(platform.runs[0].stopped == 1 && platform.runs[0].cancelled == 1)
    }

    @Test("stop does nothing when nothing is listening")
    func stopWithNothing() {
        let platform = FakePlatform()
        let (controller, delays) = make(platform)
        controller.stop()
        #expect(delays.delays.isEmpty && platform.runs.isEmpty)
    }
}
