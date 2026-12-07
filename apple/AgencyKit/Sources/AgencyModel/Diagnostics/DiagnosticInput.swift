import AgencyAPI
import AgencyProtocol
import Foundation

/// What MetricKit gave of one crash, hang, CPU exception or disk-write exception, without its own types: the app's glue fills it from the system's payload, and
/// `DiagnosticMapper` turns it into what the node takes.
public struct DiagnosticInput: Equatable, Sendable {
    public struct Frame: Equatable, Sendable {
        public let binary: String
        public let uuid: String
        public let offset: Int
        public let address: Int

        public init(binary: String, uuid: String, offset: Int, address: Int) {
            self.binary = binary
            self.uuid = uuid
            self.offset = offset
            self.address = address
        }
    }

    public let kind: DiagnosticKind
    /// The app and the OS that had the failure: a payload that arrives after an update still says which build it came from.
    public let app: AppBuild
    public let os: String
    public let from: Date
    public let to: Date
    public let signal: Int?
    public let exceptionType: Int?
    public let exceptionCode: Int?
    public let terminationReason: String?
    public let hangMs: Int?
    /// Innermost first.
    public let frames: [Frame]

    public init(
        kind: DiagnosticKind, app: AppBuild, os: String, from: Date, to: Date, signal: Int? = nil, exceptionType: Int? = nil, exceptionCode: Int? = nil,
        terminationReason: String? = nil, hangMs: Int? = nil, frames: [Frame] = []
    ) {
        self.kind = kind
        self.app = app
        self.os = os
        self.from = from
        self.to = to
        self.signal = signal
        self.exceptionType = exceptionType
        self.exceptionCode = exceptionCode
        self.terminationReason = terminationReason
        self.hangMs = hangMs
        self.frames = frames
    }
}

/// A payload with the identity of the app that had the failure: what waits on the device until the node has taken it.
public struct DiagnosticEntry: Codable, Equatable, Sendable {
    public let app: AppBuild
    public let os: String
    public let payload: DiagnosticPayload

    public init(app: AppBuild, os: String, payload: DiagnosticPayload) {
        self.app = app
        self.os = os
        self.payload = payload
    }
}

/// Makes what the node takes of what MetricKit gave, so that the node has nothing to drop: the node's limits of a payload hold on this side too, and what cannot be
/// made to hold is left out. Nothing here carries a path, an account, a node address or any text of the owner's: a frame is a binary's file name, its UUID and two numbers.
public enum DiagnosticMapper {
    /// The most frames of a payload; the innermost are kept.
    public static let maxFrames = 128
    public static let maxBinaryCharacters = 128
    public static let maxTerminationReasonCharacters = 200
    /// A payload is kept while its span ended within this many days.
    public static let keptDays = 90
    /// A span may end this long after the time of whoever reads it (clocks differ).
    public static let futureSlack: TimeInterval = 86_400

    /// The entry for `input`, or `nil` for one the node would drop whole: a span that runs backwards, ended too long ago or ends too far ahead, or an identity the node
    /// does not take in a report.
    public static func entry(from input: DiagnosticInput, now: Date) -> DiagnosticEntry? {
        guard input.from <= input.to, isWithinTime(end: input.to, now: now),
              DiagnosticReport.isLabel(input.os), DiagnosticReport.isLabel(input.app.version), DiagnosticReport.isLabel(input.app.build)
        else { return nil }
        let payload = DiagnosticPayload(
            kind: input.kind, from: Timestamp.string(from: input.from), to: Timestamp.string(from: input.to),
            signal: input.signal, exceptionType: input.exceptionType, exceptionCode: input.exceptionCode,
            terminationReason: input.terminationReason.flatMap(reason), hangMs: input.hangMs.flatMap { $0 >= 0 ? $0 : nil },
            frames: Array(input.frames.compactMap(frame).prefix(maxFrames))
        )
        return DiagnosticEntry(app: input.app, os: input.os, payload: payload)
    }

    /// Whether a span that ended at `end` is one the node keeps when it is `now`.
    public static func isWithinTime(end: Date, now: Date) -> Bool {
        end >= now.addingTimeInterval(-Double(keptDays) * 86_400) && end <= now.addingTimeInterval(futureSlack)
    }

    /// The OS's own words for why the app ended, cut to the most the node takes; `nil` when they hold a control or hidden character.
    static func reason(_ text: String) -> String? {
        guard NodeLabel.shown(text) == text else { return nil }
        return String(String.UnicodeScalarView(text.unicodeScalars.prefix(maxTerminationReasonCharacters)))
    }

    /// A frame the node takes, or `nil`: the binary a file name, the UUID of the shape 8-4-4-4-12, the numbers not negative.
    static func frame(_ frame: DiagnosticInput.Frame) -> DiagnosticFrame? {
        guard isFileName(frame.binary), isUUID(frame.uuid), frame.offset >= 0, frame.address >= 0 else { return nil }
        return DiagnosticFrame(binary: frame.binary, uuid: frame.uuid, offset: frame.offset, address: frame.address)
    }

    static func isFileName(_ text: String) -> Bool {
        !text.isEmpty && text.unicodeScalars.count <= maxBinaryCharacters && text != "." && text != ".."
            && !text.contains("/") && !text.contains("\\") && NodeLabel.shown(text) == text
    }

    static func isUUID(_ text: String) -> Bool {
        let groups = text.split(separator: "-", omittingEmptySubsequences: false)
        return groups.map(\.count) == [8, 4, 4, 4, 12] && groups.allSatisfy { $0.allSatisfy { $0.isASCII && $0.isHexDigit } }
    }
}
