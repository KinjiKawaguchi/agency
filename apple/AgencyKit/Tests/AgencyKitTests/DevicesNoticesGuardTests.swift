import Foundation
import Testing

/// The results the devices page and the number sheet tell are notices (agency#4712): the words in the primary colour and the colour on a rule at their left, never words drawn in green,
/// orange or red, which on white fall under the contrast of body text. The views are SwiftUI, which no test here compiles, so the source is read.
@Suite("Results on the devices page are notices, not coloured words")
struct DevicesNoticesGuardTests {
    private static func code(_ file: String) throws -> String {
        var url = URL(fileURLWithPath: #filePath)
        for _ in 0..<4 { url.deleteLastPathComponent() }
        let text = try String(contentsOf: url.appendingPathComponent("AgencyKit/Sources/AgencyUI/\(file)"), encoding: .utf8)
        return TicketsScreenGuardTests.code(text).split(whereSeparator: \.isWhitespace).joined(separator: " ")
    }

    private static let files = ["Devices/DevicesContent.swift", "Devices/RenameDevice.swift", "Desk/PairingCard.swift", "OrgUnits/EnterNumberSheet.swift"]

    static let required: [(file: String, code: String, why: String)] = [
        ("Devices/DevicesContent.swift", "Text(notice).font(.subheadline).wrapping().notice(Theme.danger).card()", "a failure the page was given is a notice with a red rule"),
        ("Devices/DevicesContent.swift", "Label(Ja.Devices.added, systemImage: \"checkmark.circle.fill\").font(.subheadline).wrapping().notice(Theme.good)", "this app was added: a green rule"),
        ("Devices/DevicesContent.swift", "Label(confirmed, systemImage: \"checkmark.circle.fill\").font(.footnote).wrapping().notice(Theme.good)", "a confirmed request: a green rule"),
        ("Devices/DevicesContent.swift", "Label(renamed, systemImage: \"checkmark.circle.fill\").font(.subheadline).wrapping().notice(Theme.good)", "a rename that took effect: a green rule"),
        ("Devices/DevicesContent.swift", "Label(removed, systemImage: \"checkmark.circle.fill\").font(.subheadline).wrapping().notice(Theme.good)", "a removal that took effect: a green rule"),
        ("Devices/DevicesContent.swift", "Text(Ja.Devices.compare).font(.footnote).wrapping().notice(Theme.warning)", "the sentence that says to compare the codes: an orange rule"),
        ("Desk/PairingCard.swift", "Text(Ja.Pairing.compare).font(.footnote).wrapping().notice(Theme.warning)", "the same sentence on the card of the pairing: an orange rule"),
        ("OrgUnits/EnterNumberSheet.swift", "case .saved(let text): Text(text).font(.subheadline).wrapping().notice(Theme.good)", "a number that was saved: a green rule"),
    ]

    @Test("each of them is in the source")
    func inTheSource() throws {
        var missing: [String] = []
        for item in Self.required where !(try Self.code(item.file)).contains(item.code) { missing.append("\(item.file): \(item.why)") }
        #expect(missing.isEmpty, Comment(rawValue: missing.joined(separator: "\n")))
    }

    @Test("none of these files draws words in green, orange or red")
    func noColouredWords() throws {
        for file in Self.files {
            let code = try Self.code(file)
            for colour in [".foregroundStyle(.green)", ".foregroundStyle(Theme.good)", ".foregroundStyle(Theme.warning)", ".foregroundStyle(Theme.danger)", ".foregroundStyle(.orange)", ".foregroundStyle(.red)"] {
                #expect(!code.contains(colour), "\(file) draws words in \(colour)")
            }
        }
    }
}
