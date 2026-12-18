import Foundation
import Testing

/// While the voice listens, the composer's field and the mic say so (agency#4701): the field's outline is in the mic's colour and the mic pulses, and under Reduce Motion it does not pulse.
/// The views are SwiftUI, which no test here compiles, so the source is read, as `UnitTreeGuardTests` does.
@Suite("Listening is shown on the composer's field and on the mic")
struct ListeningOnTheFieldGuardTests {
    private static func code(_ file: String) throws -> String {
        var url = URL(fileURLWithPath: #filePath)
        for _ in 0..<4 { url.deleteLastPathComponent() }
        let text = try String(contentsOf: url.appendingPathComponent("AgencyKit/Sources/AgencyUI/Talk/\(file)"), encoding: .utf8)
        return TicketsScreenGuardTests.code(text).split(whereSeparator: \.isWhitespace).joined(separator: " ")
    }

    static let required: [(file: String, code: String, why: String)] = [
        ("Composer.swift", "private var isListening: Bool { voice.map(\\.isListening) == true }", "the field knows whether the voice listens, and a composer with no voice never does"),
        ("Composer.swift", ".stroke(isListening ? Theme.danger : Theme.hairline, lineWidth: isListening ? 2 : 1)", "while it listens the field's outline is in the mic's colour"),
        ("VoiceControls.swift", ".foregroundStyle(voice.isListening ? Theme.danger :", "the mic is in that colour while it listens"),
        ("VoiceControls.swift", ".modifier(ListeningPulse(isListening: voice.isListening))", "the mic pulses while it listens"),
        ("VoiceControls.swift", "private var pulses: Bool { isListening && !reducesMotion }", "under Reduce Motion it does not pulse"),
        ("VoiceControls.swift", ".opacity(pulses && isDim ? 0.4 : 1)", "only a pulsing mic is dimmed"),
        ("VoiceControls.swift", ".animation(pulses ? .easeInOut(duration: 0.8).repeatForever(autoreverses: true) : .default, value: isDim)", "the pulse repeats while it listens and stops when it does not"),
    ]

    @Test("each of them is in the source")
    func inTheSource() throws {
        var missing: [String] = []
        for item in Self.required where !(try Self.code(item.file)).contains(item.code) { missing.append("\(item.file): \(item.why)") }
        #expect(missing.isEmpty, Comment(rawValue: missing.joined(separator: "\n")))
    }
}
