import AgencyAPI
import Foundation
import Observation

/// Where the node's own response times are read from: the home node's Client API. `NodeClient` is the real one.
public protocol NodeSpeedSource: Sendable {
    func metrics(days: Int, hourBuckets: Bool) async throws -> Metrics
}

extension NodeClient: NodeSpeedSource {}

/// What the node said of one period when it answered it.
public enum NodeSpeedAnswer: Equatable, Sendable {
    case ready(NodeSpeed)
    /// The node does not measure (404).
    case unavailable
}

/// What a period's read came to: nothing yet, the node's answer, or a failure.
public typealias NodeSpeedReading = Reading<NodeSpeedAnswer, String>

/// The node's own response times on the evaluation screen, for the owner, over a period the person chooses.
///
/// The section is the owner's: a node that says it is not (403) has nothing drawn, no alert and no hint, for good. Before the node
/// has read a period, nothing of it is drawn but a skeleton; a failed refresh leaves what was shown for that period.
@MainActor
@Observable
public final class NodeSpeedStore {
    /// The periods to choose from, in days.
    public static let periods = [1, 7, 30]

    public private(set) var days = 1
    /// What each period's last read came to; a period never read has none (it is `loading`), which is not the same as nothing measured.
    public private(set) var readings: [Int: NodeSpeedReading] = [:]
    /// The node said the viewer is not its owner: nothing of the section is drawn.
    public private(set) var isHidden = false

    /// Whether any period has been read, to whatever it came: before that nothing is drawn but a skeleton, so that a viewer who is not the owner sees no
    /// heading flash and go. It is about the section, not a count: a period's own reading is `reading(forDays:)`.
    public var isAnyPeriodRead: Bool { !readings.isEmpty }

    /// The reason of an unreadable period whose reasons are not said: the node could not answer (503, or an answer that cannot be read), which is said plainly.
    public nonisolated static let noReason = ""

    @ObservationIgnored private let source: any NodeSpeedSource

    public init(source: any NodeSpeedSource) {
        self.source = source
    }

    /// What the chosen period came to.
    public var reading: NodeSpeedReading { reading(forDays: days) }

    /// What a period came to: `loading` before it has been read, even when another period has been.
    public func reading(forDays period: Int) -> NodeSpeedReading { readings[period] ?? .loading }

    public func choose(days: Int) async {
        guard Self.periods.contains(days), days != self.days else { return }
        self.days = days
        await refresh()
    }

    /// Reads a period (the chosen one when none is named) without choosing it: the settings' row asks for the last day while the owner's choice on the evaluation
    /// screen stays what it was.
    public func refresh(days period: Int? = nil) async {
        guard !isHidden else { return }
        let days = period ?? days
        let outcome: NodeSpeedReading
        do {
            // The hours of a range of up to 7 days are asked for with their buckets, which is what the hourly trend draws from.
            outcome = .complete(.ready(NodeSpeed(try await source.metrics(days: days, hourBuckets: HourTrend.hasHours(days: days)))))
        } catch NodeError.http(403, _) {
            isHidden = true
            return
        } catch NodeError.http(404, _) {
            outcome = .complete(.unavailable)
        } catch NodeError.http(503, _) {
            outcome = .unreadable(failures: [ReadFailure(why: Self.noReason)])
        } catch NodeError.unreadable {
            outcome = .unreadable(failures: [ReadFailure(why: Self.noReason)])
        } catch where DeskStore.isCancelled(error) {
            return
        } catch {
            outcome = .unreadable(failures: [ReadFailure(why: DeskStore.reason(error))])
        }
        // What is on screen for the period stays when a refresh fails.
        if readings[days]?.isReady == true, !outcome.isReady { return }
        readings[days] = outcome
    }
}

extension Reading where Value == NodeSpeedAnswer {
    /// Whether the node answered with numbers.
    var isReady: Bool {
        if case .ready? = whole { true } else { false }
    }
}
