import Foundation
import Testing

/// What the desk says of whether this phone is added must come from an answer of the node, and a read that failed must be asked again (agency#2212). The views are not
/// compiled by the tests of the package on Linux, so the lines that connect the store to the screen are read here.
@Suite("The desk's add state comes from the node's answer")
struct PairingWiringGuardTests {
    private static func collapsed(_ relative: String) throws -> String {
        var url = URL(fileURLWithPath: #filePath)
        for _ in 0..<4 { url.deleteLastPathComponent() }
        let text = try String(contentsOf: url.appendingPathComponent(relative), encoding: .utf8)
        let code = text.split(separator: "\n", omittingEmptySubsequences: false).filter { !$0.trimmingCharacters(in: .whitespaces).hasPrefix("//") }
        return code.joined(separator: " ").split(whereSeparator: \.isWhitespace).joined(separator: " ")
    }

    @Test("both places that give the request screen the phone's state say 'checked' only for an answer of the node")
    func checkedIsAnAnswer() throws {
        let text = try Self.collapsed("AgencyKit/Sources/AgencyUI/Desk/DeskScreen.swift")
        #expect(text.components(separatedBy: "isDeviceChecked: pairing.map(\\.hasAnswer) ?? true").count == 3)
        #expect(!text.contains("status != .checking"))
    }

    @Test("a phone that waits to be approved, and one whose state could not be read, ask again by themselves")
    func failedReadAsksAgain() throws {
        let text = try Self.collapsed("AgencyKit/Sources/AgencyUI/Desk/DeskScreen.swift")
        #expect(text.contains("case .waiting?, .failed?: true"))
        #expect(text.contains(".task(id: needsAnotherRead) { while needsAnotherRead, !Task.isCancelled {"))
    }
}
