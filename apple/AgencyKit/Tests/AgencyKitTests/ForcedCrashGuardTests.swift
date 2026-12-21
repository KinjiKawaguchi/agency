import Foundation
import Testing

/// A debug build can be asked to end itself on purpose (`-AgencyForceCrash`), so that a crash report can be followed to the home node. The ending is in a debug build only, both apps
/// ask for it first thing when they have launched, and its argument is the one the guide for the apps names. The app targets are not compiled on Linux, so the sources are read, as
/// `DiagnosticsWiringGuardTests` does.
@Suite("A forced crash is a debug build's alone")
struct ForcedCrashGuardTests {
    private static func code(_ path: String) throws -> String {
        TicketsScreenGuardTests.code(try String(contentsOf: NoTrapGuardTests.root().appendingPathComponent(path), encoding: .utf8))
    }

    @Test("the one line that ends the app stands alone inside `#if DEBUG`, with no other branch")
    func onlyInDebug() throws {
        let text = try Self.code("Shared/Native/ForcedCrash.swift")
        #expect(text.components(separatedBy: "fatalError(").count == 2, "one ending")
        #expect(text.contains("#if DEBUG if isAsked() { fatalError("), "the ending is the first thing in the debug branch, and only when the argument asks")
        #expect(text.contains(") } #endif }"), "the debug branch ends right after it")
        #expect(!text.contains("#else") && !text.contains("#elseif") && text.components(separatedBy: "#if").count == 2, "no other branch can bring the ending into a release build")
    }

    @Test("both apps ask for it first thing when they have launched")
    func bothAsk() throws {
        #expect(try Self.code("App/Push/AppDelegate.swift").contains("-> Bool { ForcedCrash.endIfAsked() UNUserNotificationCenter"))
        #expect(try Self.code("Mac/Push/MacAppDelegate.swift").contains("applicationDidFinishLaunching(_ notification: Notification) { ForcedCrash.endIfAsked() UNUserNotificationCenter"))
    }

    @Test("the argument is the one the guide for the apps names")
    func argument() throws {
        #expect(try Self.code("Shared/Native/ForcedCrash.swift").contains("static let argument = \"-AgencyForceCrash\""))
    }
}
