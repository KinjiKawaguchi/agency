import AgencyAPI
import Foundation

// What an agent's timeline says on a screen: the plan as rows, with the times worked out against the time of the answer (the node's clock, never this
// device's). Words are not chosen here.

/// What a step is drawn as: its state, and a step being done that the node finds unchanged.
public enum ShownKind: Equatable, Sendable {
    case todo, doing, waiting, blocked, unchanged, paused, done, dropped

    var isOver: Bool { self == .done || self == .dropped }
}

public struct ShownRun: Equatable, Sendable, Identifiable {
    public let id: String
    /// `nil` when the answer gives none, which does not say that one was withheld.
    public let text: String?
    public let isRunning: Bool
    /// How long it ran, or has run.
    public let duration: TimeInterval
}

public struct ShownStep: Equatable, Sendable, Identifiable {
    public let id: String
    public let kind: ShownKind
    /// `nil` when the answer gives none; `isWithheld` says whether the node left a text of this step out.
    public let title: String?
    public let line: String?
    public let isWithheld: Bool
    /// The first time the answer holds of it and, once over, the last; `nil` for a step with none.
    public let begunAt: Instant?
    public let endedAt: Instant?
    /// The answer holds what ended from its `since` on: a step whose first time is not later than that may have begun before `begunAt`. A time that
    /// ended before `since` and was followed by one after it cannot be told at all, so neither `begunAt` nor `duration` is all a step ever took.
    public let mayHaveBegunEarlier: Bool
    /// How long it took or has taken from `begunAt`; a step made of steps has one only once it is over.
    public let duration: TimeInterval?
    /// How long it has waited, been paused or not changed.
    public let held: TimeInterval?
    public let runs: [ShownRun]
    /// The open requests of the agent that this step was under way for.
    public let requests: [String]
    public let steps: [ShownRow]
}

/// A row of a plan: a step, or the steps done long ago under one row.
public enum ShownRow: Equatable, Sendable, Identifiable {
    case step(ShownStep)
    case fold(id: String, steps: [ShownStep])

    public var id: String {
        switch self {
        case .step(let step): step.id
        case .fold(let id, _): id
        }
    }
}

public struct PlanProgress: Equatable, Sendable {
    public let done: Int
    public let total: Int
}

public struct ShownPlan: Equatable, Sendable {
    public let rows: [ShownRow]
    public let progress: PlanProgress
    /// The runs that belong to no step on this screen.
    public let runs: [ShownRun]

    /// The plan of `agent` as the answer of `generatedAt` has it, which holds what ended from `since` on. `nil` for an agent that cannot be read,
    /// which is not an agent with no plan.
    public init?(_ agent: AgentTimeline, generatedAt: Instant, since: Instant) {
        guard !agent.isUnreadable else { return nil }
        let ids = Set(Self.ids(of: agent.steps))
        func isOfAStep(_ run: BackgroundRun) -> Bool { run.step.map { ids.contains($0) } ?? false }
        let builder = Builder(
            now: generatedAt.date,
            since: since.date,
            runs: Dictionary(grouping: agent.runs.filter(isOfAStep), by: { $0.step }),
            requests: Dictionary(grouping: agent.requests, by: \.step))
        rows = builder.rows(agent.steps)
        progress = Self.progress(of: rows)
        runs = agent.runs.filter { !isOfAStep($0) }.map(builder.run)
    }

    /// A step given up before it began is no part of what was done, and is no longer part of the plan.
    private static func isShown(_ step: TimelineStep) -> Bool { step.state != .dropped || !step.spans.isEmpty }

    private static func ids(of steps: [TimelineStep]) -> [String] {
        steps.filter(isShown).flatMap { [$0.id] + ids(of: $0.steps) }
    }

    /// How many of these steps are done, of those not given up.
    private static func progress(of rows: [ShownRow]) -> PlanProgress {
        let steps = rows.flatMap { row -> [ShownStep] in
            switch row {
            case .step(let step): [step]
            case .fold(_, let steps): steps
            }
        }.filter { $0.kind != .dropped }
        return PlanProgress(done: steps.filter { $0.kind == .done }.count, total: steps.count)
    }

    /// What every row of a plan is made against.
    private struct Builder {
        /// Four or more done steps at the head of a list leave the last of them in sight and the others under one row.
        private static let foldFrom = 4
        /// A list of nothing but done steps is folded only from this length.
        private static let foldAllDoneFrom = 6

        let now: Date
        let since: Date
        let runs: [String?: [BackgroundRun]]
        let requests: [String: [StepRequest]]

        func rows(_ steps: [TimelineStep]) -> [ShownRow] {
            folded(steps.filter(ShownPlan.isShown).map(step))
        }

        func run(_ run: BackgroundRun) -> ShownRun {
            ShownRun(id: run.id, text: run.text, isRunning: run.to == nil, duration: elapsed(run.from, to: run.to?.date ?? now))
        }

        private func elapsed(_ from: Instant, to: Date) -> TimeInterval { max(0, to.timeIntervalSince(from.date)) }

        private func step(_ step: TimelineStep) -> ShownStep {
            let kind = self.kind(of: step)
            let begunAt = step.spans.first?.from
            let endedAt: Instant? = begunAt != nil && kind.isOver ? step.spans.last?.to ?? step.changedAt : nil
            let isTimed = step.steps.isEmpty || kind.isOver
            return ShownStep(
                id: step.id, kind: kind, title: step.title, line: kind == .unchanged || !step.steps.isEmpty ? nil : step.line,
                isWithheld: step.isWithheld, begunAt: begunAt, endedAt: endedAt, mayHaveBegunEarlier: begunAt.map { $0.date <= since } ?? false,
                duration: isTimed ? begunAt.map { elapsed($0, to: endedAt?.date ?? now) } : nil,
                held: heldSince(step, kind: kind).map { elapsed($0, to: now) }, runs: (runs[step.id] ?? []).map(run),
                requests: (requests[step.id] ?? []).map(\.id), steps: rows(step.steps))
        }

        private func kind(of step: TimelineStep) -> ShownKind {
            switch step.state {
            case .todo: .todo
            case .doing: step.isUnchanged ? .unchanged : .doing
            case .waiting: .waiting
            case .blocked: .blocked
            case .paused: .paused
            case .done: .done
            case .dropped: .dropped
            }
        }

        private func heldSince(_ step: TimelineStep, kind: ShownKind) -> Instant? {
            guard step.steps.isEmpty else { return nil }
            if kind == .paused || kind == .unchanged { return step.changedAt }
            guard kind == .waiting else { return nil }
            // A wait with no end is still going.
            return step.spans.last { $0.state == .waiting && $0.to == nil }?.from ?? step.changedAt
        }

        private func folded(_ steps: [ShownStep]) -> [ShownRow] {
            let done = steps.prefix { $0.kind == .done }.count
            let rows = steps.map(ShownRow.step)
            guard done >= Self.foldFrom, done < steps.count || done >= Self.foldAllDoneFrom, let first = steps.first else { return rows }
            return [.fold(id: "fold:\(first.id)", steps: Array(steps.prefix(done - 1)))] + rows.dropFirst(done - 1)
        }
    }
}
