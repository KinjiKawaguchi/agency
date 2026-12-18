import Foundation
import Testing

/// The codes the owner compares when adding a device follow the text size and are never shrunk (agency#4693): they are a text style or a scaled metric, may wrap onto a second line, and
/// carry no minimum scale factor. The views are SwiftUI, which no test here compiles, so the source is read, as `UnitTreeGuardTests` does.
@Suite("The pairing codes grow with the text")
struct PairingCodeSizeGuardTests {
    private static func code(_ file: String) throws -> String {
        var url = URL(fileURLWithPath: #filePath)
        for _ in 0..<4 { url.deleteLastPathComponent() }
        let text = try String(contentsOf: url.appendingPathComponent("AgencyKit/Sources/AgencyUI/\(file)"), encoding: .utf8)
        return TicketsScreenGuardTests.code(text).split(whereSeparator: \.isWhitespace).joined(separator: " ")
    }

    static let required: [(file: String, code: String, why: String)] = [
        ("Desk/PairingCard.swift", "Text(code) .font(.system(.largeTitle, design: .monospaced, weight: .bold))", "the code of a device waiting to be added is a text style, so it follows the text size"),
        ("Devices/DevicesContent.swift", "@ScaledMetric(relativeTo: .largeTitle) private var codeSize: CGFloat = 30", "the code of this phone grows with the text"),
        ("Devices/DevicesContent.swift", ".font(.system(size: codeSize, weight: .bold, design: .monospaced))", "and is drawn at that size"),
    ]

    @Test("each of them is in the source")
    func inTheSource() throws {
        var missing: [String] = []
        for item in Self.required where !(try Self.code(item.file)).contains(item.code) { missing.append("\(item.file): \(item.why)") }
        #expect(missing.isEmpty, Comment(rawValue: missing.joined(separator: "\n")))
    }

    @Test("a code is never shrunk to fit and has no fixed size")
    func neverShrunk() throws {
        for file in ["Desk/PairingCard.swift", "Devices/DevicesContent.swift"] {
            let code = try Self.code(file)
            for forbidden in ["minimumScaleFactor", ".system(size: 34", ".system(size: 30"] {
                #expect(!code.contains(forbidden), "\(file) has \(forbidden)")
            }
        }
    }
}
