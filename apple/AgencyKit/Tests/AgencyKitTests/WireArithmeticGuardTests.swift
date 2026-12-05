import Foundation
import Testing

/// A number from a node is added, taken from and converted through `WireNumber` (agency#2308): a `Double` made an `Int` with `Int(_:)` ends the app when it is past the range of `Int`
/// (a number past the range of `Int`, an infinity, a number that is none), and a sum of counts ends it when it passes `Int.max`. So the code of the wire types and of the model has no plain `Int(_:)` and
/// no fold that starts from 0, but the ones listed here with the reason they cannot trap. `Int(exactly:)`, `Int(clamping:)` and the like say what they do and are not read. The app
/// targets are not compiled on Linux, so the text is what is read, with the comments and the text of strings blanked as `NoTrapScanner` does.
@Suite("Numbers from a node go through WireNumber")
struct WireArithmeticGuardTests {
    struct Finding: Equatable {
        let file: String
        let kind: String
        /// The statement from the match on, as far as the next 120 characters of code.
        let window: String
    }

    struct Rule {
        let kind: String
        let pattern: String
    }

    static let rules = [
        Rule(kind: "Int(_:)", pattern: #"\bU?Int(?:8|16|32|64)?\((?!exactly:|clamping:|truncatingIfNeeded:|bitPattern:)"#),
        Rule(kind: "fold", pattern: #"\breduce\(\s*0"#),
    ]

    static let folders = ["AgencyKit/Sources/AgencyModel/", "AgencyKit/Sources/AgencyAPI/"]

    /// Where the conversions and the sums are made: the only file that may use what the rules refuse.
    static let entry = "AgencyKit/Sources/AgencyAPI/Wire/WireNumber.swift"

    /// A use that stays, found by the file, the kind and a piece of the statement, with why it cannot trap.
    struct Exception {
        let file: String
        let kind: String
        let snippet: String
        let why: String
    }

    private static let text = "a String: Int(String) is nil when the digits do not fit, and never traps"
    private static let doubles = "a sum of Doubles goes to infinity and never traps, and every conversion of one to an Int is WireNumber.rounded"
    private static let lengths = "a sum of the lengths of lists held in memory, which cannot pass Int.max"

    static let exceptions: [Exception] = [
        Exception(file: "Compatibility/NodeCompatibility.swift", kind: "Int(_:)", snippet: "Int(part) :", why: "a part of at most nine digits, which fits an Int"),
        Exception(file: "Wording/JaFormat.swift", kind: "Int(_:)", snippet: "Int($0) }", why: text),
        Exception(file: "Desk/MarkdownBlocks.swift", kind: "Int(_:)", snippet: "Int(digits)", why: text),
        Exception(file: "Outcomes/TrendLayout.swift", kind: "Int(_:)", snippet: "Int(parts[", why: text),
        Exception(file: "Outcomes/NumberCheck.swift", kind: "Int(_:)", snippet: "Int(parts[", why: text),
        Exception(file: "Outcomes/NumberCheck.swift", kind: "Int(_:)", snippet: "Int($0) }", why: text),
        Exception(file: "Outcomes/OutcomeFormat.swift", kind: "Int(_:)", snippet: "Int(parts[", why: text),
        Exception(file: "Outcomes/OutcomeFormat.swift", kind: "Int(_:)", snippet: "Int($0) }", why: text),
        Exception(file: "TextLinks/LinkTarget.swift", kind: "Int(_:)", snippet: "Int(label)", why: text),
        Exception(file: "TextLinks/LinkScanner.swift", kind: "Int(_:)", snippet: "Int(text[", why: text),
        Exception(file: "Evaluation/EvaluationSeries.swift", kind: "Int(_:)", snippet: "Int($0) }", why: text),
        Exception(file: "People/Identity.swift", kind: "Int(_:)", snippet: "Int(hash % UInt32(hueCount))", why: "the remainder of a UInt32 by a small count, which fits an Int"),
        Exception(file: "People/Identity.swift", kind: "Int(_:)", snippet: "UInt32(hueCount)", why: "the count of hues, a small constant"),
        Exception(file: "Telemetry/CallSample.swift", kind: "Int(_:)", snippet: "Int(max(0, milliseconds))", why: "an Int64 count of milliseconds of a local clock, which fits an Int on a 64-bit device"),
        Exception(file: "Costs/UsageChart.swift", kind: "fold", snippet: "reduce(0, +) }", why: doubles),
        Exception(file: "Costs/UsageChart.swift", kind: "fold", snippet: "reduce(0, +), values", why: doubles),
        Exception(file: "Costs/UsageChart.swift", kind: "fold", snippet: "$1.costUsd }", why: doubles),
        Exception(file: "Outcomes/CostOnDays.swift", kind: "fold", snippet: "reduce(0.0)", why: doubles),
        Exception(file: "Evaluation/EvaluationSeries.swift", kind: "fold", snippet: "$1.costUsd }", why: doubles),
        Exception(file: "Evaluation/EffortAnalysis.swift", kind: "fold", snippet: "costUsd ?? 0", why: doubles),
        Exception(file: "Evaluation/EvaluationCharts.swift", kind: "fold", snippet: "$0 + ($1 ?? 0)", why: doubles),
        Exception(file: "Evaluation/EvaluationCharts.swift", kind: "fold", snippet: "reduce(0, +) return ChartDay(", why: doubles),
        Exception(file: "Evaluation/TeamEffortReport.swift", kind: "fold", snippet: "reduce(0, +) }.max()", why: doubles),
        Exception(file: "Overview/OverviewStore.swift", kind: "fold", snippet: "$1.costUsd }", why: doubles),
        Exception(file: "Overview/OverviewStore.swift", kind: "fold", snippet: "reduce(0, +), counts.filter", why: lengths),
        Exception(file: "Overview/TeamSummary.swift", kind: "fold", snippet: "$0 + $1.count }", why: lengths),
        Exception(file: "Inbox/InboxList.swift", kind: "fold", snippet: "$0 + $1.count }", why: lengths),
        Exception(file: "Widget/DeskReading.swift", kind: "fold", snippet: "$1.teams.count }", why: lengths),
        Exception(file: "OrgChart/OrgTree.swift", kind: "fold", snippet: "$0 + $1.mine }", why: lengths),
    ]

    static func findings(in source: String, file: String) -> [Finding] {
        guard file != entry, folders.contains(where: file.hasPrefix) else { return [] }
        let code = NoTrapScanner.blankedCode(of: source).split(whereSeparator: \.isWhitespace).joined(separator: " ")
        var found: [Finding] = []
        for rule in rules {
            guard let expression = try? NSRegularExpression(pattern: rule.pattern) else { continue }
            for match in expression.matches(in: code, range: NSRange(code.startIndex..., in: code)) {
                guard let range = Range(match.range, in: code) else { continue }
                found.append(Finding(file: file, kind: rule.kind, window: String(code[range.lowerBound...].prefix(120))))
            }
        }
        return found
    }

    static func isExcused(_ finding: Finding, by exceptions: [Exception]) -> Bool {
        exceptions.contains { finding.file.hasSuffix($0.file) && $0.kind == finding.kind && finding.window.contains($0.snippet) }
    }

    @Test("no plain Int(_:) and no fold from 0 in the wire types and the model, besides the ones listed with their reason")
    func everythingGoesThroughWireNumber() throws {
        let files = try NoTrapGuardTests.sources(under: NoTrapGuardTests.root())
        #expect(files[Self.entry] != nil, "WireNumber is where this expects it")
        #expect(files.keys.filter { $0.hasPrefix(Self.folders[0]) }.count > 100, "the scan reads the sources of the model")
        let loose = files.keys.sorted().flatMap { Self.findings(in: files[$0] ?? "", file: $0) }.filter { !Self.isExcused($0, by: Self.exceptions) }
        #expect(loose.isEmpty, Comment(rawValue: loose.map { "\($0.file): \($0.kind): \($0.window.prefix(100))" }.joined(separator: "\n")))
    }

    @Test("an exception has a reason, and a use that is gone takes its exception with it")
    func exceptionsAreLive() throws {
        let files = try NoTrapGuardTests.sources(under: NoTrapGuardTests.root())
        let found = files.keys.sorted().flatMap { Self.findings(in: files[$0] ?? "", file: $0) }
        for exception in Self.exceptions {
            #expect(!exception.why.isEmpty, "\(exception.file): an exception needs its reason")
            #expect(found.contains { Self.isExcused($0, by: [exception]) }, "\(exception.file): \(exception.kind) \(exception.snippet) is not in the code any more: delete the exception")
        }
    }

    private func kinds(_ source: String, file: String = "AgencyKit/Sources/AgencyModel/X.swift") -> [String] { Self.findings(in: source, file: file).map(\.kind) }

    @Test("the scan sees the conversion of a number and the fold from 0, and not the ones that say what they do")
    func scanSees() {
        #expect(kinds("let a = Int(value.rounded())") == ["Int(_:)"])
        #expect(kinds("let a = Int(tenths)") == ["Int(_:)"])
        #expect(kinds("let a = UInt64(value)") == ["Int(_:)"])
        #expect(kinds("let a = Int32(value)") == ["Int(_:)"])
        #expect(kinds("let a = values.reduce(0, +)") == ["fold"])
        #expect(kinds("let a = values.reduce(0) { $0 + $1.count }") == ["fold"])
        #expect(kinds("let a = values.reduce( 0.0) { $0 + $1 }") == ["fold"])
        #expect(kinds("let a = Int(exactly: value)").isEmpty)
        #expect(kinds("let a = Int(clamping: value)").isEmpty)
        #expect(kinds("let a = Int(truncatingIfNeeded: value)").isEmpty)
        #expect(kinds("let a = WireNumber.rounded(value)").isEmpty)
        #expect(kinds("let a = WireNumber.sum(values)").isEmpty)
        #expect(kinds("let a = values.reduce(into: [:]) { $0[$1] = 1 }").isEmpty)
        #expect(kinds("let point = CGPoint(x: 1, y: 2)").isEmpty, "a name that ends in Int is not Int")
    }

    @Test("a comment or the text of a string is not a conversion, and WireNumber itself and the other targets are not read")
    func scanIgnores() {
        #expect(kinds("// let a = Int(value.rounded())").isEmpty)
        #expect(kinds("let note = \"Int(value) and reduce(0, +)\"").isEmpty)
        #expect(kinds("return Int(whole)", file: Self.entry).isEmpty)
        #expect(kinds("return Int(whole)", file: "AgencyKit/Sources/AgencyUI/Y.swift").isEmpty)
        #expect(kinds("return Int(whole)", file: "AgencyKit/Sources/AgencyAPI/Wire/Y.swift") == ["Int(_:)"])
    }

    @Test("an exception frees the use it names, and no other kind, file or statement")
    func exceptionsAreExact() {
        let finding = Finding(file: "AgencyKit/Sources/AgencyModel/Wording/JaFormat.swift", kind: "Int(_:)", window: "Int($0) }")
        let exception = Exception(file: "Wording/JaFormat.swift", kind: "Int(_:)", snippet: "Int($0) }", why: "a String")
        #expect(Self.isExcused(finding, by: [exception]))
        #expect(!Self.isExcused(Finding(file: "AgencyKit/Sources/AgencyModel/Wording/Ja.swift", kind: "Int(_:)", window: finding.window), by: [exception]), "another file")
        #expect(!Self.isExcused(Finding(file: finding.file, kind: "fold", window: finding.window), by: [exception]), "another kind")
        #expect(!Self.isExcused(Finding(file: finding.file, kind: "Int(_:)", window: "Int(value.rounded())"), by: [exception]), "another statement")
    }
}
