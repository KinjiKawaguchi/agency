import AgencyProtocol
import Foundation

/// Who sent a report (`POST /api/diagnostics`, `docs/protocol.md`, "Diagnostics").
public enum DiagnosticClient: String, Codable, Equatable, Sendable { case ios, mac }

/// The coarse kind of device the app ran on, never a model.
public enum DeviceClass: String, Codable, Equatable, Sendable { case iPhone, iPad, Mac }

public enum DiagnosticKind: String, Codable, Equatable, Sendable { case crash, hang, cpuException, diskWrite }

/// The app's own version and build.
public struct AppBuild: Codable, Equatable, Hashable, Sendable {
    public let version: String
    public let build: String

    public init(version: String, build: String) {
        self.version = version
        self.build = build
    }
}

/// One entry of a call stack, innermost first, as the OS gives it: the build layout and nothing of the owner's.
public struct DiagnosticFrame: Codable, Equatable, Sendable {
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

/// One crash, hang, CPU exception or disk-write exception. `from` and `to` are the RFC 3339 times of the span MetricKit reports.
public struct DiagnosticPayload: Codable, Equatable, Sendable {
    public let kind: DiagnosticKind
    public let from: String
    public let to: String
    public let signal: Int?
    public let exceptionType: Int?
    public let exceptionCode: Int?
    public let terminationReason: String?
    /// How long the app did not answer, in milliseconds (a hang).
    public let hangMs: Int?
    public let frames: [DiagnosticFrame]

    public init(
        kind: DiagnosticKind, from: String, to: String, signal: Int? = nil, exceptionType: Int? = nil, exceptionCode: Int? = nil,
        terminationReason: String? = nil, hangMs: Int? = nil, frames: [DiagnosticFrame]
    ) {
        self.kind = kind
        self.from = from
        self.to = to
        self.signal = signal
        self.exceptionType = exceptionType
        self.exceptionCode = exceptionCode
        self.terminationReason = terminationReason
        self.hangMs = hangMs
        self.frames = frames
    }

    /// When the span ended, or `nil` for a time that is not RFC 3339.
    public var end: Date? { Timestamp.date(from: to) }

    var json: JSONValue {
        var members: [JSONValue.Member] = [.init("kind", .string(kind.rawValue)), .init("from", .string(from)), .init("to", .string(to))]
        for (name, number) in [("signal", signal), ("exceptionType", exceptionType), ("exceptionCode", exceptionCode), ("hangMs", hangMs)] {
            if let number { members.append(.init(name, .integer(number))) }
        }
        if let terminationReason { members.append(.init("terminationReason", .string(terminationReason))) }
        members.append(.init("frames", .array(frames.map(Self.json))))
        return .object(members)
    }

    private static func json(_ frame: DiagnosticFrame) -> JSONValue {
        .object([
            .init("binary", .string(frame.binary)), .init("uuid", .string(frame.uuid)),
            .init("offset", .integer(frame.offset)), .init("address", .integer(frame.address)),
        ])
    }
}

/// What an app sends to its own home node: its identity and a batch of payloads (`POST /api/diagnostics`, owner only).
public struct DiagnosticReport: Decodable, Equatable, Sendable {
    /// The most payloads of one report; the node answers 400 for more.
    public static let maxPayloads = 20
    /// The most bytes of a body: the Client API's own limit, which is the protocol's `MOST_BODY_BYTES`. More is a 413.
    public static let maxBytes = 64 * 1024
    /// The longest `os`, `app.version` and `app.build`.
    public static let maxLabelCharacters = 64

    public let client: DiagnosticClient
    public let app: AppBuild
    /// Like `iOS 26.1`.
    public let os: String
    public let deviceClass: DeviceClass
    public let payloads: [DiagnosticPayload]

    public init(client: DiagnosticClient, app: AppBuild, os: String, deviceClass: DeviceClass, payloads: [DiagnosticPayload]) {
        self.client = client
        self.app = app
        self.os = os
        self.deviceClass = deviceClass
        self.payloads = payloads
    }

    /// The request body: canonical JSON, the same bytes as the node reads.
    public var body: Data {
        get throws { try Data(CanonicalJSON.encode(json).utf8) }
    }

    var json: JSONValue {
        .object([
            .init("client", .string(client.rawValue)),
            .init("app", .object([.init("version", .string(app.version)), .init("build", .string(app.build))])),
            .init("os", .string(os)), .init("deviceClass", .string(deviceClass.rawValue)),
            .init("payloads", .array(payloads.map(\.json))),
        ])
    }

    /// Whether `text` is a label the node takes in a report (`os`, `app.version`, `app.build`): not empty, at most 64 characters, and no control or
    /// hidden character. A report with another is a 400 that stores nothing.
    public static func isLabel(_ text: String) -> Bool {
        !text.isEmpty && text.unicodeScalars.count <= maxLabelCharacters && NodeLabel.shown(text) == text
    }

    /// Whether the identity of this report is one the node takes.
    public var hasValidLabels: Bool { Self.isLabel(os) && Self.isLabel(app.version) && Self.isLabel(app.build) }

    /// The report that takes the most of `pending`, from its first, within the node's limits of payloads and bytes. Empty when the first alone does not fit.
    public func taking(_ pending: [DiagnosticPayload]) -> DiagnosticReport {
        var taken: [DiagnosticPayload] = []
        var size = (try? DiagnosticReport(client: client, app: app, os: os, deviceClass: deviceClass, payloads: []).body.count) ?? 0
        for payload in pending.prefix(Self.maxPayloads) {
            let own = ((try? Data(CanonicalJSON.encode(payload.json).utf8).count) ?? Int.max) + 1
            guard size + own <= Self.maxBytes else { break }
            size += own
            taken.append(payload)
        }
        return DiagnosticReport(client: client, app: app, os: os, deviceClass: deviceClass, payloads: taken)
    }
}

/// What the node did with a report: the payloads it kept, the ones it had already, and the ones it dropped.
public struct DiagnosticAnswer: Decodable, Equatable, Sendable {
    public let accepted: Int
    public let duplicates: Int
    public let dropped: Int

    public init(accepted: Int, duplicates: Int, dropped: Int) {
        self.accepted = accepted
        self.duplicates = duplicates
        self.dropped = dropped
    }
}
