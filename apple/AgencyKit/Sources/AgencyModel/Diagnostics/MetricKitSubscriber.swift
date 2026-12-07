#if canImport(MetricKit)
import AgencyAPI
import AgencyKit
import Foundation
import MetricKit

/// Asks MetricKit for the crashes, hangs, CPU exceptions and disk-write exceptions of this app and hands them to `DiagnosticIntake`. The system calls `didReceive` on a thread
/// of its own, so the payloads are made into plain values there and the work moves to the main actor through `SystemCallback`; nothing of MetricKit's own types crosses.
public final class MetricKitSubscriber: NSObject, MXMetricManagerSubscriber, Sendable {
    private static let once = Once()

    /// Subscribes the app, once, and takes what the system kept from the days before as well: a diagnostic that came while the app was not running is delivered at the next launch,
    /// and a delivery that was missed is still in `pastDiagnosticPayloads`. A payload that comes twice is kept once.
    @MainActor
    public static func start(into intake: DiagnosticIntake) {
        guard once.first() else { return }
        let subscriber = MetricKitSubscriber(intake: intake)
        subscribers.append(subscriber)
        MXMetricManager.shared.add(subscriber)
        subscriber.deliver(MXMetricManager.shared.pastDiagnosticPayloads)
    }

    /// The system does not keep the subscriber alive.
    @MainActor private static var subscribers: [MetricKitSubscriber] = []

    private let intake: DiagnosticIntake

    private init(intake: DiagnosticIntake) {
        self.intake = intake
    }

    public func didReceive(_ payloads: [MXDiagnosticPayload]) {
        deliver(payloads)
    }

    /// The system's thread ends here: what is handed to the main actor is plain values.
    private func deliver(_ payloads: [MXDiagnosticPayload]) {
        let inputs = payloads.flatMap(Self.diagnostics).map(\.input)
        guard !inputs.isEmpty else { return }
        let intake = intake
        SystemCallback.hop { intake.take(inputs) }
    }

    private static func diagnostics(of payload: MXDiagnosticPayload) -> [MetricKitDiagnostic] {
        let span = (begin: payload.timeStampBegin, end: payload.timeStampEnd)
        let crashes = (payload.crashDiagnostics ?? []).map { crash in
            make(.crash, crash, crash.callStackTree, span, signal: crash.signal, exceptionType: crash.exceptionType, exceptionCode: crash.exceptionCode, reason: crash.terminationReason)
        }
        let hangs = (payload.hangDiagnostics ?? []).map { hang in
            make(.hang, hang, hang.callStackTree, span, hangSeconds: hang.hangDuration.converted(to: .seconds).value)
        }
        let cpu = (payload.cpuExceptionDiagnostics ?? []).map { make(.cpuException, $0, $0.callStackTree, span) }
        let disk = (payload.diskWriteExceptionDiagnostics ?? []).map { make(.diskWrite, $0, $0.callStackTree, span) }
        return crashes + hangs + cpu + disk
    }

    private static func make(
        _ kind: DiagnosticKind, _ diagnostic: MXDiagnostic, _ tree: MXCallStackTree, _ span: (begin: Date, end: Date), signal: NSNumber? = nil, exceptionType: NSNumber? = nil,
        exceptionCode: NSNumber? = nil, reason: String? = nil, hangSeconds: Double? = nil
    ) -> MetricKitDiagnostic {
        MetricKitDiagnostic(
            kind: kind, appVersion: diagnostic.applicationVersion, appBuild: diagnostic.metaData.applicationBuildVersion, os: diagnostic.metaData.osVersion,
            begin: span.begin, end: span.end, signal: signal?.intValue, exceptionType: exceptionType?.intValue, exceptionCode: exceptionCode?.intValue,
            terminationReason: reason, hangSeconds: hangSeconds, callStackTree: tree.jsonRepresentation()
        )
    }
}

/// Lets the first caller through and nobody after.
private final class Once: @unchecked Sendable {
    private let lock = NSLock()
    private var isDone = false

    func first() -> Bool {
        lock.withLock {
            defer { isDone = true }
            return !isDone
        }
    }
}
#endif
