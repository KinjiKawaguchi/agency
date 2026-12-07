import Foundation
import Testing

/// What MetricKit says of the app's failures is reported to the home node that is open and to no other, and is removed with the node. The app target is not compiled on Linux, so the
/// sources are read here, as `ForgetWiringGuardTests` does.
@Suite("Crash and hang reports go to the home node only")
struct DiagnosticsWiringGuardTests {
    private static func code(_ path: String) throws -> String {
        var url = URL(fileURLWithPath: #filePath)
        for _ in 0..<4 { url.deleteLastPathComponent() }
        return TicketsScreenGuardTests.code(try String(contentsOf: url.appendingPathComponent(path), encoding: .utf8))
    }

    private static func flat(_ text: String) -> String { text.split(whereSeparator: \.isWhitespace).joined(separator: " ") }

    @Test("a report is sent only by the reporter, and the session's reporter sends through the client of its own home node")
    func onlyTheHomeNode() throws {
        let files = try NoTrapGuardTests.sources(under: NoTrapGuardTests.root())
        let callers = files.filter { $0.value.contains("reportDiagnostics(") }.keys.sorted()
        #expect(callers == [
            "AgencyKit/Sources/AgencyAPI/NodeClient.swift", "AgencyKit/Sources/AgencyModel/Diagnostics/DiagnosticReporter.swift",
        ], "no other code sends a report: \(callers)")
        let session = Self.flat(try Self.code("Shared/Native/NativeSession.swift"))
        #expect(session.contains("diagnostics = DiagnosticReporter( sender: client, storage: DiagnosticFiles.storage(host: homeNode.host),"), "the node's own client and the node's own file")
    }

    @Test("the reporter of the home node that is open takes what MetricKit gives, and is sent to when the app is in front and when the desk is read")
    func attached() throws {
        let model = Self.flat(try Self.code("Shared/Shell/ShellModel.swift"))
        #expect(model.contains("session = made takeDiagnostics(for: made)"))
        #expect(model.contains("DiagnosticIntake.shared.attach(session.diagnostics)"))
        #expect(model.contains("MetricKitSubscriber.start(into: .shared)"))
        #expect(model.contains("case .loaded: push.noteSignedIn() sendDiagnostics()"), "when the desk is read the viewer is known")
        let chrome = Self.flat(try Self.code("Shared/Shell/ShellChrome.swift"))
        #expect(chrome.contains("} else if phase == .active { model.sendDiagnostics() }"))
    }

    @Test("forgetting a node removes the file of its reports, and the file is the node's own")
    func forgotten() throws {
        let store = Self.flat(try Self.code("Shared/HomeNodeStore.swift"))
        #expect(store.contains("FileMessageOutboxStorage.forget(host: host) DiagnosticFiles.forget(host: host)"))
        let files = Self.flat(try Self.code("Shared/Native/DiagnosticFiles.swift"))
        #expect(files.contains("static func forget(host: String) { try? FileManager.default.removeItem(at: url(host: host)) }"))
        #expect(files.contains("appendingPathComponent(\"diagnostics-\\(safe).json\")"), "one file for each host")
    }
}
