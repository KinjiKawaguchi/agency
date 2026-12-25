import AgencyProtocol
import Foundation

/// `GET /api/orgs/<org>/teams/<team>/timelines` (`docs/protocol.md`, "Timelines"): what each agent of a team plans and does. It is read as the web reads it
/// (`web/src/api/timelineAnswers.ts`): a plan is never drawn in part, so an agent with a step, a run or a request that cannot be read is given as unreadable,
/// with none of it, and a shorter plan is never taken for the whole. The other agents of the answer are still read.
public struct Timelines: Decodable, Equatable, Sendable {
    public let org: String
    public let team: String
    /// The node's clock when it answered: every time on a screen is worked out against it, never against this device's.
    public let generatedAt: Instant
    public let since: Instant
    public let agents: [AgentTimeline]

    private enum Keys: String, CodingKey { case org, team, generatedAt, since, agents }

    public init(from decoder: any Decoder) throws {
        let container = try decoder.container(keyedBy: Keys.self)
        org = try container.filled(forKey: .org)
        team = try container.filled(forKey: .team)
        generatedAt = try container.decode(Instant.self, forKey: .generatedAt)
        since = try container.decode(Instant.self, forKey: .since)
        agents = try container.decode([AgentTimeline].self, forKey: .agents)
    }

    public init(org: String, team: String, generatedAt: Instant, since: Instant, agents: [AgentTimeline]) {
        self.org = org
        self.team = team
        self.generatedAt = generatedAt
        self.since = since
        self.agents = agents
    }
}

/// One agent's plan, the runs in its background and the open requests its steps were under way for.
public struct AgentTimeline: Decodable, Equatable, Sendable {
    /// The most steps of steps a reader goes into. The node refuses a plan deeper than four: this only keeps the reader from running out of stack.
    static let mostDepth = 16

    /// The agent's name in the team's runtime: shown without hidden characters, and `$name` as written for matching the team's people.
    @ShownWithRaw public private(set) var name: String
    public let steps: [TimelineStep]
    public let runs: [BackgroundRun]
    public let requests: [StepRequest]
    /// The agent's record cannot be read, which is not the same as an agent with no plan.
    public let isUnreadable: Bool

    private enum Keys: String, CodingKey { case name, steps, runs, requests, isUnreadable }
    private struct Plan {
        let steps: [TimelineStep]
        let runs: [BackgroundRun]
        let requests: [StepRequest]
    }

    public init(from decoder: any Decoder) throws {
        let container = try decoder.container(keyedBy: Keys.self)
        // An agent with no name fails the answer: nothing could be said of whom.
        let written = try container.filled(forKey: .name)
        var plan: Plan?
        do {
            if try !container.decode(Bool.self, forKey: .isUnreadable) {
                plan = Plan(
                    steps: try container.decode([TimelineStep].self, forKey: .steps),
                    runs: try container.decode([BackgroundRun].self, forKey: .runs),
                    requests: try container.decode([StepRequest].self, forKey: .requests))
            }
        } catch is DecodingError {
            plan = nil
        }
        _name = ShownWithRaw(wrappedValue: written)
        steps = plan?.steps ?? []
        runs = plan?.runs ?? []
        requests = plan?.requests ?? []
        isUnreadable = plan == nil
    }

    public init(name: String, steps: [TimelineStep] = [], runs: [BackgroundRun] = [], requests: [StepRequest] = [], isUnreadable: Bool = false) {
        _name = ShownWithRaw(wrappedValue: name)
        self.steps = steps
        self.runs = runs
        self.requests = requests
        self.isUnreadable = isUnreadable
    }
}

/// Where a step stands. A closed list: a state the app cannot name cannot be drawn, so the agent that has one is unreadable.
public enum StepState: String, Decodable, Sendable {
    case todo, doing, waiting, blocked, paused, done, dropped
}

/// One step of a plan, and the steps it is made of.
public struct TimelineStep: Decodable, Equatable, Sendable {
    public let id: String
    /// `nil` when the node gave none, as when it was withheld.
    @ShownIfPresent public private(set) var title: String?
    @ShownIfPresent public private(set) var ref: String?
    public let state: StepState
    @ShownIfPresent public private(set) var line: String?
    public let isWithheld: Bool
    public let changedAt: Instant
    /// The node has seen no change of a step being done for long.
    public let isUnchanged: Bool
    public let spans: [StepSpan]
    public let steps: [TimelineStep]

    private enum Keys: String, CodingKey { case id, title, ref, state, line, isWithheld, changedAt, isUnchanged, spans, steps }

    public init(from decoder: any Decoder) throws {
        // Each step on the way down is under a key `steps`; the check is made before anything below is read.
        guard decoder.codingPath.filter({ $0.stringValue == Keys.steps.stringValue }).count <= AgentTimeline.mostDepth else {
            throw DecodingError.dataCorrupted(.init(codingPath: decoder.codingPath, debugDescription: "a plan too deep to read"))
        }
        let container = try decoder.container(keyedBy: Keys.self)
        id = try container.filled(forKey: .id)
        _title = ShownIfPresent(wrappedValue: try container.filledIfThere(forKey: .title))
        _ref = ShownIfPresent(wrappedValue: try container.filledIfThere(forKey: .ref))
        state = try container.decode(StepState.self, forKey: .state)
        _line = ShownIfPresent(wrappedValue: try container.filledIfThere(forKey: .line))
        isWithheld = try container.decode(Bool.self, forKey: .isWithheld)
        changedAt = try container.decode(Instant.self, forKey: .changedAt)
        isUnchanged = try container.decode(Bool.self, forKey: .isUnchanged)
        spans = try container.decode([StepSpan].self, forKey: .spans)
        steps = try container.decode([TimelineStep].self, forKey: .steps)
    }

    public init(
        id: String, title: String? = nil, ref: String? = nil, state: StepState, line: String? = nil, isWithheld: Bool = false, changedAt: Instant, isUnchanged: Bool = false,
        spans: [StepSpan] = [], steps: [TimelineStep] = []
    ) {
        self.id = id
        _title = ShownIfPresent(wrappedValue: title)
        _ref = ShownIfPresent(wrappedValue: ref)
        self.state = state
        _line = ShownIfPresent(wrappedValue: line)
        self.isWithheld = isWithheld
        self.changedAt = changedAt
        self.isUnchanged = isUnchanged
        self.spans = spans
        self.steps = steps
    }
}

/// A time a step spent in a state. One with no end is still going.
public struct StepSpan: Decodable, Equatable, Sendable {
    public let state: StepState
    public let from: Instant
    public let to: Instant?

    private enum Keys: String, CodingKey { case state, from, to }

    public init(from decoder: any Decoder) throws {
        let container = try decoder.container(keyedBy: Keys.self)
        state = try container.decode(StepState.self, forKey: .state)
        from = try container.decode(Instant.self, forKey: .from)
        to = container.contains(.to) ? try container.decode(Instant.self, forKey: .to) : nil
    }

    public init(state: StepState, from: Instant, to: Instant? = nil) {
        self.state = state
        self.from = from
        self.to = to
    }
}

/// Something that ran, or runs, in the agent's background.
public struct BackgroundRun: Decodable, Equatable, Sendable {
    public let id: String
    /// `nil` when it was withheld.
    @ShownIfPresent public private(set) var text: String?
    /// The id of the step it was started under, when it was under one.
    public let step: String?
    public let from: Instant
    /// `nil` while it runs.
    public let to: Instant?

    private enum Keys: String, CodingKey { case id, text, step, from, to }

    public init(from decoder: any Decoder) throws {
        let container = try decoder.container(keyedBy: Keys.self)
        id = try container.filled(forKey: .id)
        _text = ShownIfPresent(wrappedValue: try container.filledIfThere(forKey: .text))
        step = try container.filledIfThere(forKey: .step)
        from = try container.decode(Instant.self, forKey: .from)
        to = container.contains(.to) ? try container.decode(Instant.self, forKey: .to) : nil
    }

    public init(id: String, text: String? = nil, step: String? = nil, from: Instant, to: Instant? = nil) {
        self.id = id
        _text = ShownIfPresent(wrappedValue: text)
        self.step = step
        self.from = from
        self.to = to
    }
}

/// An open request of the agent, and the step it was under way for.
public struct StepRequest: Decodable, Equatable, Sendable {
    public let id: String
    public let step: String

    private enum Keys: String, CodingKey { case id, step }

    public init(from decoder: any Decoder) throws {
        let container = try decoder.container(keyedBy: Keys.self)
        id = try container.filled(forKey: .id)
        step = try container.filled(forKey: .step)
    }

    public init(id: String, step: String) {
        self.id = id
        self.step = step
    }
}

extension KeyedDecodingContainer {
    /// A text that is there and is not empty.
    fileprivate func filled(forKey key: Key) throws -> String {
        let text = try decode(String.self, forKey: key)
        guard !text.isEmpty else { throw DecodingError.dataCorruptedError(forKey: key, in: self, debugDescription: "empty") }
        return text
    }

    /// A text the node may leave out; one that is there, `null` too, has to be a text that is not empty.
    fileprivate func filledIfThere(forKey key: Key) throws -> String? {
        contains(key) ? try filled(forKey: key) : nil
    }
}
