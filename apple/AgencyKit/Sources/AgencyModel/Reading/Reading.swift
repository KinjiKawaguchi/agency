/// What a screen has of a read of the node: nothing yet, part of it, a failure, or all of it. A count and an empty line ("no requests", "no tasks") are true
/// only of the whole, so only `complete` has a value; what a `partial` holds is called `readSoFar`, a name that says it is not the whole. `ReadingGuardTests`
/// keeps the stores from describing a read in any other way. The web has the same type with the same four cases (`web/src/shared/reading/reading.ts`).

/// A part of a read that is not yet whole, and why.
public struct Missing<Part: Sendable & Hashable>: Equatable, Sendable {
    public enum State: Equatable, Sendable {
        /// Not answered yet.
        case loading
        /// The read failed.
        case unreadable
        /// Answered, but the answer says it is cut.
        case partial
    }

    public let part: Part
    public let state: State
    public let why: String?

    public init(part: Part, state: State, why: String? = nil) {
        self.part = part
        self.state = state
        self.why = why
    }
}

/// A read that failed: which part (when the read has parts) and the words of the failure.
public struct ReadFailure<Part: Sendable & Hashable>: Equatable, Sendable {
    public let part: Part?
    public let why: String

    public init(part: Part? = nil, why: String) {
        self.part = part
        self.why = why
    }
}

public enum Reading<Value: Sendable, Part: Sendable & Hashable>: Sendable {
    case loading
    /// Some of the read, and which parts are missing. `readSoFar` is not the whole: no count and no empty line is true of it.
    case partial(readSoFar: Value, missing: [Missing<Part>])
    case unreadable(failures: [ReadFailure<Part>])
    /// All of it. `refreshFailed` is the words of a later read that failed: the screen keeps what it has and says so.
    case complete(Value, refreshFailed: String? = nil)

    /// The whole, or nil: a number, an empty line or a list that says "none" is drawn from this and from nothing else.
    public var whole: Value? {
        if case let .complete(value, _) = self { return value }
        return nil
    }

    /// A number that is the whole's: only a `complete` reading has one. Anything else is nil, which a screen draws as a placeholder, never as 0.
    public func countOf(_ count: (Value) -> Int) -> Int? {
        whole.map(count)
    }

    /// The same reading with its content worked on: the whole of a `complete`, what was read of a `partial`. `loading` and `unreadable` have none.
    public func map<Other: Sendable>(_ transform: (Value) -> Other) -> Reading<Other, Part> {
        switch self {
        case .loading:
            return .loading
        case let .partial(readSoFar, missing):
            return .partial(readSoFar: transform(readSoFar), missing: missing)
        case let .unreadable(failures):
            return .unreadable(failures: failures)
        case let .complete(value, refreshFailed):
            return .complete(transform(value), refreshFailed: refreshFailed)
        }
    }
}

extension Reading: Equatable where Value: Equatable {}
