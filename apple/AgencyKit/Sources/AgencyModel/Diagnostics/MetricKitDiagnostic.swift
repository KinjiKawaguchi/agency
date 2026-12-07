import AgencyAPI
import Foundation

/// What one MetricKit diagnostic says, as plain values: the glue that holds MetricKit's own types copies each into a field and nothing else, so what is decided with them is read
/// and tested here without a payload from the system, which cannot be made outside it.
public struct MetricKitDiagnostic: Equatable, Sendable {
    public let kind: DiagnosticKind
    public let appVersion: String
    public let appBuild: String
    /// MetricKit's own words for the OS, like `iPhone OS 26.1 (23B85)`.
    public let os: String
    /// The span of the payload that held the diagnostic.
    public let begin: Date
    public let end: Date
    public let signal: Int?
    public let exceptionType: Int?
    public let exceptionCode: Int?
    public let terminationReason: String?
    /// How long a hang lasted, in seconds.
    public let hangSeconds: Double?
    /// `MXCallStackTree.jsonRepresentation()`.
    public let callStackTree: Data?

    public init(
        kind: DiagnosticKind, appVersion: String, appBuild: String, os: String, begin: Date, end: Date, signal: Int? = nil, exceptionType: Int? = nil,
        exceptionCode: Int? = nil, terminationReason: String? = nil, hangSeconds: Double? = nil, callStackTree: Data? = nil
    ) {
        self.kind = kind
        self.appVersion = appVersion
        self.appBuild = appBuild
        self.os = os
        self.begin = begin
        self.end = end
        self.signal = signal
        self.exceptionType = exceptionType
        self.exceptionCode = exceptionCode
        self.terminationReason = terminationReason
        self.hangSeconds = hangSeconds
        self.callStackTree = callStackTree
    }

    /// What the reporter takes. A hang's length is in whole milliseconds, and left out when it is not a length (not a number, below zero, or beyond what an `Int` holds).
    public var input: DiagnosticInput {
        DiagnosticInput(
            kind: kind, app: AppBuild(version: appVersion, build: appBuild), os: os, from: begin, to: end, signal: signal, exceptionType: exceptionType,
            exceptionCode: exceptionCode, terminationReason: terminationReason, hangMs: hangSeconds.flatMap(Self.milliseconds),
            frames: callStackTree.map(CallStackTree.frames) ?? []
        )
    }

    private static func milliseconds(_ seconds: Double) -> Int? {
        guard seconds >= 0 else { return nil }
        return Int(exactly: (seconds * 1_000).rounded())
    }
}
