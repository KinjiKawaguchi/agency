import AgencyAPI
import Foundation
import Observation

/// Where the node's own response times are read from: the home node's Client API. `NodeClient` is the real one.
public protocol NodeSpeedSource: Sendable {
    func metrics(days: Int, hourBuckets: Bool) async throws -> Metrics
}

extension NodeClient: NodeSpeedSource {}

/// What one period's read came to.
public enum NodeSpeedAnswer: Equatable, Sendable {
    case ready(NodeSpeed)
    /// The node does not measure (404).
    case unavailable
    /// The node answered, but not in a way that can be read, or could not (503). Said plainly, with none of its reasons.
    case couldNotAnswer
    case failed(String)
}

/// The node's own response times on the evaluation screen, for the owner, over a period the person chooses.
///
/// The section is the owner's: a node that says it is not (403) has nothing drawn, no alert and no hint, for good. Before the node
/// has answered a period, nothing of it is drawn but a skeleton; a failed refresh leaves what was shown for that period.
@MainActor
@Observable
public final class NodeSpeedStore {
    /// The periods to choose from, in days.
    public static let periods = [1, 7, 30]

    public private(set) var days = 1
    /// What each period's last read came to; a period never read has none, which is not the same as nothing measured.
    public private(set) var answers: [Int: NodeSpeedAnswer] = [:]
    /// The node said the viewer is not its owner: nothing of the section is drawn.
    public private(set) var isHidden = false

    /// Whether the node has answered at least once, for any period: before that nothing is drawn but a skeleton, so that a viewer who
    /// is not the owner sees no heading flash and go.
    public var hasAnswered: Bool { !answers.isEmpty }

    @ObservationIgnored private let source: any NodeSpeedSource

    public init(source: any NodeSpeedSource) {
        self.source = source
    }

    /// What the chosen period came to, or `nil` before it has been read.
    public var answer: NodeSpeedAnswer? { answers[days] }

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
        let outcome: NodeSpeedAnswer
        do {
            // The hours of a range of up to 7 days are asked for with their buckets, which is what the hourly trend draws from.
            outcome = .ready(NodeSpeed(try await source.metrics(days: days, hourBuckets: HourTrend.hasHours(days: days))))
        } catch NodeError.http(403, _) {
            isHidden = true
            return
        } catch NodeError.http(404, _) {
            outcome = .unavailable
        } catch NodeError.http(503, _) {
            outcome = .couldNotAnswer
        } catch NodeError.unreadable {
            outcome = .couldNotAnswer
        } catch where DeskStore.isCancelled(error) {
            return
        } catch {
            outcome = .failed(DeskStore.reason(error))
        }
        // What is on screen for the period stays when a refresh fails.
        if case .ready? = answers[days], !outcome.isReady { return }
        answers[days] = outcome
    }
}

extension NodeSpeedAnswer {
    var isReady: Bool {
        if case .ready = self { true } else { false }
    }
}
