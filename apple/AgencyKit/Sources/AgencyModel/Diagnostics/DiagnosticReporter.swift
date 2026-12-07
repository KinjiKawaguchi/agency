import AgencyAPI
import AgencyKit
import Foundation

/// Where a report goes: the home node's `POST /api/diagnostics`.
public protocol DiagnosticSending: Sendable {
    func reportDiagnostics(_ report: DiagnosticReport) async throws -> DiagnosticAnswer
}

extension NodeClient: DiagnosticSending {}

/// Where the payloads wait between launches. A write that fails is not an error of the app: what waits stays in memory and is sent from there.
public protocol DiagnosticStorage: Sendable {
    func load() throws -> [DiagnosticEntry]
    func save(_ entries: [DiagnosticEntry]) throws
}

/// What the app keeps of what MetricKit says about its crashes and hangs until the owner's home node has taken it, and nowhere else: a payload is kept on the device,
/// at most `maxWaiting` of them (the oldest go first), and sent to the home node only (`POST /api/diagnostics`, owner only); the node keeps it for the owner and sends it
/// nowhere. A retry is safe: the node counts a payload it has as a duplicate.
///
/// What the node answers decides what happens to what was sent: taken (2xx) or refused for good (400) it leaves; a payload that alone is over the node's size (413) it is
/// dropped, and a report that is over it is cut in half and sent again; too many reports (429, 503, and the other answers that another try may change) it waits, for the
/// time the node says when it says; no answer (the network) it waits for the next time; the owner's alone (403) and no such route (404, 405) it stops for the session.
@MainActor
public final class DiagnosticReporter {
    /// What waits at most on the device.
    public static let maxWaiting = 20
    /// The longest wait the app obeys: a node that says more is tried again after this.
    static let longestWait: TimeInterval = 86_400

    private let sender: any DiagnosticSending
    private let storage: any DiagnosticStorage
    private let client: DiagnosticClient
    private let deviceClass: DeviceClass
    private let standing: @MainActor () -> Standing
    private let now: @Sendable () -> Date
    private var waiting: [DiagnosticEntry]
    private var isSending = false
    private var notBefore: Date?
    /// The node said it will not take reports from this app: nothing more is sent in this session.
    public private(set) var isStopped = false

    /// What waits on the device.
    public var entries: [DiagnosticEntry] { waiting }

    /// - Parameter standing: what the node said the viewer is. Only the owner's reports are taken, so a guest keeps and sends none; until the node has said, what
    ///   waits waits.
    public init(
        sender: any DiagnosticSending, storage: any DiagnosticStorage, client: DiagnosticClient, deviceClass: DeviceClass,
        standing: @escaping @MainActor () -> Standing, now: @escaping @Sendable () -> Date = Date.init
    ) {
        self.sender = sender
        self.storage = storage
        self.client = client
        self.deviceClass = deviceClass
        self.standing = standing
        self.now = now
        waiting = (try? storage.load()) ?? []
    }

    /// Keeps what MetricKit gave and sends it, when it can be sent. What the node would drop is left out, and so is what already waits: the system gives a payload again
    /// when a delivery was missed.
    public func receive(_ inputs: [DiagnosticInput]) async {
        let at = now()
        let made = inputs.compactMap { DiagnosticMapper.entry(from: $0, now: at) }
        let new = made.reduce(into: [DiagnosticEntry]()) { kept, entry in
            if !waiting.contains(entry), !kept.contains(entry) { kept.append(entry) }
        }
        guard !new.isEmpty, !standing().isGuest else { return await send() }
        waiting = Array((waiting + new).suffix(Self.maxWaiting))
        keep()
        await send()
    }

    /// Sends what waits: at the start, when the app comes to the foreground, and after a payload came.
    public func send() async {
        guard !isStopped, !isSending else { return }
        switch standing() {
        case .member: break
        case .guest:
            waiting.removeAll()
            keep()
            return
        case .loading, .unknown: return
        }
        isSending = true
        defer { isSending = false }
        while let report = nextReport() {
            guard await send(report) else { return }
        }
    }

    /// The next report: the payloads at the front that share an identity, the ones that ended too long ago left out first.
    private func nextReport() -> DiagnosticReport? {
        let before = waiting.count
        waiting.removeAll { entry in !(entry.payload.end.map { DiagnosticMapper.isWithinTime(end: $0, now: now()) } ?? false) }
        if waiting.count != before { keep() }
        if let notBefore, now() < notBefore { return nil }
        guard let first = waiting.first else { return nil }
        let same = Array(waiting.prefix { $0.app == first.app && $0.os == first.os })
        let identity = DiagnosticReport(client: client, app: first.app, os: first.os, deviceClass: deviceClass, payloads: [])
        guard identity.hasValidLabels else {
            drop(same.count)
            return nextReport()
        }
        let report = identity.taking(same.map(\.payload))
        guard !report.payloads.isEmpty else {
            drop(1)
            return nextReport()
        }
        return report
    }

    /// Hands one report to the node and says whether another may follow.
    private func send(_ report: DiagnosticReport) async -> Bool {
        var report = report
        while true {
            do {
                _ = try await sender.reportDiagnostics(report)
                drop(report.payloads.count)
                return true
            } catch NodeError.http(let status, _) where status == 400 {
                drop(report.payloads.count)
                return true
            } catch NodeError.http(let status, _) where status == 413 {
                guard report.payloads.count > 1 else {
                    drop(1)
                    return true
                }
                report = DiagnosticReport(
                    client: report.client, app: report.app, os: report.os, deviceClass: report.deviceClass,
                    payloads: Array(report.payloads.prefix(report.payloads.count / 2))
                )
            } catch NodeError.http(let status, _) where [403, 404, 405].contains(status) {
                isStopped = true
                return false
            } catch NodeError.busy(_, _, let retryAfter) {
                notBefore = now().addingTimeInterval(min(max(retryAfter, 0), Self.longestWait))
                return false
            } catch {
                // No answer, or one that another try may change: what waits stays, and is sent the next time.
                return false
            }
        }
    }

    private func drop(_ count: Int) {
        waiting.removeFirst(min(count, waiting.count))
        keep()
    }

    private func keep() {
        try? storage.save(waiting)
    }
}

/// Kept in memory: for tests.
public final class MemoryDiagnosticStorage: DiagnosticStorage, @unchecked Sendable {
    private let lock = NSLock()
    private var stored: [DiagnosticEntry]
    public var failsToWrite = false

    public init(_ entries: [DiagnosticEntry] = []) { stored = entries }

    /// What is kept, for a test to look at.
    public var entries: [DiagnosticEntry] { lock.withLock { stored } }

    public func load() throws -> [DiagnosticEntry] { lock.withLock { stored } }

    public func save(_ entries: [DiagnosticEntry]) throws {
        try lock.withLock {
            if failsToWrite { throw CocoaError(.fileWriteUnknown) }
            stored = entries
        }
    }
}
