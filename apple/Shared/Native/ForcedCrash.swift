import Foundation

/// A debug build that is launched with `-AgencyForceCrash` ends itself at launch, on purpose, so that the way a crash takes to the owner's home node can be followed once on a device
/// (what the system records of it, what MetricKit hands to the app at a later launch, `DiagnosticReporter`, `agency diagnostics` on the node): `docs/apple.md`, "Seeing a crash on
/// the node". MetricKit gives a crash when the system decides, so no run of a machine can wait for it; this is the one end of the way that a person can start. The ending is
/// compiled only into a debug build: a release build has no such line, and `ForcedCrashGuardTests` fails for one that is not inside `#if DEBUG`.
enum ForcedCrash {
    static let argument = "-AgencyForceCrash"

    static func isAsked(in arguments: [String] = ProcessInfo.processInfo.arguments) -> Bool {
        arguments.contains(argument)
    }

    /// Called first thing when the app has launched.
    static func endIfAsked() {
        #if DEBUG
        if isAsked() { fatalError("\(argument): the app ends on purpose, to follow its crash report to the home node") }
        #endif
    }
}
