import Foundation

/// Where what MetricKit says of a failure goes: to the reporter of the home node that is open, and to no other. MetricKit tells the app once, whichever node it has open and
/// whether or not a session is made yet, so what comes when no reporter is attached waits here, in memory and in small number, until one is. A new reporter replaces the one
/// before it (the home node was switched), so that a payload is reported by one node only.
@MainActor
public final class DiagnosticIntake {
    public static let shared = DiagnosticIntake()

    /// The most inputs that wait for a reporter; the oldest go first.
    static let maxWaiting = 100

    private weak var reporter: DiagnosticReporter?
    private var waiting: [DiagnosticInput] = []

    public init() {}

    /// What waits for a reporter.
    var waitingCount: Int { waiting.count }

    /// The reporter that takes what comes from now on, and what has been waiting.
    public func attach(_ reporter: DiagnosticReporter) {
        self.reporter = reporter
        let kept = waiting
        waiting = []
        guard !kept.isEmpty else { return }
        Task { await reporter.receive(kept) }
    }

    /// What MetricKit gave: to the attached reporter, or kept until there is one.
    public func take(_ inputs: [DiagnosticInput]) {
        guard !inputs.isEmpty else { return }
        guard let reporter else {
            waiting = Array((waiting + inputs).suffix(Self.maxWaiting))
            return
        }
        Task { await reporter.receive(inputs) }
    }
}
