/// One part of a read that has parts, and what was read of it.
public struct ReadPart<Part: Sendable & Hashable, Value: Sendable>: Sendable {
    public let part: Part
    public let value: Value

    public init(part: Part, value: Value) {
        self.part = part
        self.value = value
    }
}

extension ReadPart: Equatable where Value: Equatable {}

/// The reading of a read that has parts (a team each, an answer each): whole only when every part is. Some parts read and the rest not is `partial`, naming each
/// part that is missing and why; no part read is `loading` while any part is still being asked, and `unreadable` once every part has failed. A read of no parts
/// is whole (there is nothing to wait for), so "no teams" is said of an org that has none, and of nothing else.
public func readingOfParts<Part: Sendable & Hashable, Value: Sendable, Inner: Sendable & Hashable>(
    _ parts: [(part: Part, reading: Reading<Value, Inner>)]
) -> Reading<[ReadPart<Part, Value>], Part> {
    var read: [ReadPart<Part, Value>] = []
    var missing: [Missing<Part>] = []
    var failures: [ReadFailure<Part>] = []
    var isAsking = false
    for (part, reading) in parts {
        switch reading {
        case let .complete(value, _):
            read.append(ReadPart(part: part, value: value))
        case let .partial(readSoFar, _):
            read.append(ReadPart(part: part, value: readSoFar))
            missing.append(Missing(part: part, state: .partial))
        case .loading:
            isAsking = true
            missing.append(Missing(part: part, state: .loading))
        case let .unreadable(partFailures):
            failures.append(contentsOf: partFailures.map { ReadFailure(part: part, why: $0.why) })
            missing.append(Missing(part: part, state: .unreadable, why: partFailures.first?.why))
        }
    }
    if missing.isEmpty { return .complete(read) }
    if read.isEmpty { return isAsking ? .loading : .unreadable(failures: failures) }
    return .partial(readSoFar: read, missing: missing)
}
