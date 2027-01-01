import Foundation
import Testing

/// A client never shows a placeholder for what the node has not answered: a count or an empty line ("no requests") is true only of a read that is whole. `Reading`
/// (`AgencyModel/Reading`) has a value only in its `complete` case, so a screen cannot draw a count from the other three. A store that describes its read in its
/// own way (an enum of `idle`/`loading`/`loaded`/`failed` and a `hasAnswered` flag) lets a screen skip that, so the source is read here, as the other guards do: a
/// file of `AgencyModel` that declares `enum Loading` or `hasAnswered` is a failure, unless `ReadingExceptions` lists it with a day and an issue. The same rule is
/// on the web (`web/src/shared/reading/readingRule.ts`).
@Suite("A store describes its read with Reading, not with a loading state of its own")
struct ReadingGuardTests {
    private static func root(from file: String = #filePath) -> URL {
        var url = URL(fileURLWithPath: file)
        for _ in 0..<4 { url.deleteLastPathComponent() }
        return url
    }

    /// The text without comment lines and without the inside of string literals, so that words in a comment or a message are not a declaration.
    static func code(_ text: String) -> String {
        text.split(separator: "\n", omittingEmptySubsequences: false)
            .filter { !$0.trimmingCharacters(in: .whitespaces).hasPrefix("//") }
            .joined(separator: "\n")
            .replacingOccurrences(of: #""(?:[^"\\\n]|\\.)*""#, with: "\"\"", options: .regularExpression)
    }

    /// What in the text is a loading state of its own: the declarations the rule is about. An `enum Loading` is one when it has the case `idle` or `loading` (the
    /// wording's `Ja.Loading` is a namespace of texts, not a state).
    static func ownStates(in text: String) -> [String] {
        let declarations = [
            (#"\benum\s+Loading\b[^{]*\{[^}]*\bcase\s+(?:idle|loading)\b"#, "enum Loading"),
            (#"\b(?:let|var)\s+hasAnswered\b"#, "hasAnswered"),
        ]
        let code = Self.code(text)
        return declarations.filter { code.range(of: $0.0, options: .regularExpression) != nil }.map(\.1)
    }

    /// The files of `AgencyModel` (from `apple/`) that declare one, except the type itself.
    static func flagged(under root: URL) throws -> [String] {
        let model = root.appendingPathComponent("AgencyKit/Sources/AgencyModel")
        let files = FileManager.default.enumerator(at: model, includingPropertiesForKeys: nil)?.compactMap { $0 as? URL } ?? []
        return try files
            .filter { $0.pathExtension == "swift" && !$0.path.contains("/AgencyModel/Reading/") }
            .filter { !ownStates(in: try String(contentsOf: $0, encoding: .utf8)).isEmpty }
            .map { String($0.path.dropFirst(root.path.count + 1)) }
            .sorted()
    }

    /// What is wrong between the flagged files and the exceptions on `today` (`yyyy-MM-dd`): a store with no exception, an exception for a store that is clean
    /// (moved, or gone), one past its day, and one without a valid day or an issue.
    static func problems(flagged: [String], exceptions: [ReadingExceptions.Entry], today: String) -> [String] {
        var found: [String] = []
        for file in flagged where !exceptions.contains(where: { $0.file == file }) {
            found.append("\(file) describes its read with a loading state of its own: read through Reading, or list it in ReadingExceptions with a day and an issue")
        }
        for entry in exceptions {
            let isDay = entry.until.range(of: #"^\d{4}-(0[1-9]|1[0-2])-(0[1-9]|[12]\d|3[01])$"#, options: .regularExpression) != nil
            if !isDay || entry.issue.range(of: #"^#[1-9]\d*$"#, options: .regularExpression) == nil {
                found.append("\(entry.file): an exception needs a day (yyyy-MM-dd) and an issue (#N)")
            } else if entry.until < today {
                found.append("\(entry.file): its exception ended on \(entry.until) (\(entry.issue)): move the store to Reading")
            }
            if !flagged.contains(entry.file) {
                found.append("\(entry.file): listed in ReadingExceptions but it declares no loading state of its own: delete the line")
            }
        }
        return found
    }

    private static func todayText() -> String {
        let formatter = DateFormatter()
        formatter.calendar = Calendar(identifier: .gregorian)
        formatter.locale = Locale(identifier: "en_US_POSIX")
        formatter.timeZone = TimeZone(identifier: "UTC")
        formatter.dateFormat = "yyyy-MM-dd"
        return formatter.string(from: Date())
    }

    @Test("every store of AgencyModel reads through Reading, or is in ReadingExceptions with a day and an issue, and none is past its day")
    func storesRead() throws {
        let problems = Self.problems(flagged: try Self.flagged(under: Self.root()), exceptions: ReadingExceptions.all, today: Self.todayText())
        #expect(problems.isEmpty, Comment(rawValue: problems.joined(separator: "\n")))
    }

    @Test("the scan sees both declarations however they are written, and not the words in a comment or a string")
    func scanSees() {
        #expect(Self.ownStates(in: "public enum Loading: Equatable, Sendable {\n case idle\n}") == ["enum Loading"])
        #expect(Self.ownStates(in: "public private(set) var hasAnswered = false") == ["hasAnswered"])
        #expect(Self.ownStates(in: "    public enum  Loading {\n case loading }\n  let hasAnswered: Bool") == ["enum Loading", "hasAnswered"])
        #expect(Self.ownStates(in: "// public enum Loading { }\n/// var hasAnswered = false\nlet text = \"enum Loading var hasAnswered\"").isEmpty)
        #expect(Self.ownStates(in: "public enum Loading {\n    public static let title = \"Loading\"\n}").isEmpty, "a namespace of words named Loading is not a state")
        #expect(Self.ownStates(in: "var reading: Reading<[Ticket], String> = .loading\nvar hasAnsweredAt: Date? = nil\nenum LoadingKind { }").isEmpty, "a store on Reading, and names that only start the same")
        // A count of a read that is not whole is nil, not 0: that is what `Reading` is for (see ReadingTests).
    }

    @Test("a store with a state of its own and no exception fails, and so do an exception that is stale, past its day, or without a day or an issue")
    func problemsAreFound() {
        let store = "AgencyKit/Sources/AgencyModel/Tickets/TicketsStore.swift"
        func entry(_ until: String = "2026-12-31", _ issue: String = "#2057") -> [ReadingExceptions.Entry] {
            [ReadingExceptions.Entry(file: store, until: until, issue: issue, why: "x")]
        }
        #expect(Self.problems(flagged: [store], exceptions: entry(), today: "2026-12-04").isEmpty)
        #expect(Self.problems(flagged: [store], exceptions: entry(), today: "2026-12-31").isEmpty, "the day itself is still allowed")
        #expect(Self.problems(flagged: [store], exceptions: [], today: "2026-12-04").count == 1, "no exception")
        #expect(Self.problems(flagged: [], exceptions: entry(), today: "2026-12-04").count == 1, "the store moved: the line is stale")
        #expect(Self.problems(flagged: [store], exceptions: entry(), today: "2027-01-01").count == 1, "past its day")
        #expect(Self.problems(flagged: [store], exceptions: entry("soon"), today: "2026-12-04").count == 1, "no day")
        #expect(Self.problems(flagged: [store], exceptions: entry("2026-13-01"), today: "2026-12-04").count == 1, "not a day")
        #expect(Self.problems(flagged: [store], exceptions: entry("2026-12-31", "later"), today: "2026-12-04").count == 1, "no issue")
    }
}
