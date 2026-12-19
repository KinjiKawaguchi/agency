import Foundation
import Testing

/// The desk is the requests the owner decides and the way a decision is made: the pile and its filters, a request open with its explanation, the box that sends the decision and the confirmation before it, and the sign-in that runs again when the node asks for it. The rules are tested in `AgencyModel`; the lines that connect them to a screen are in SwiftUI and app files that no test here compiles. A line that is missing leaves a
/// screen that does not do what its rules say, and nothing else fails, so the source is read here, as `TicketsScreenGuardTests` does.
/// The rows are not in this file: each feature keeps its own in a file of `AgencyKit/GuardRows/DeskWiring/`, one JSON object a line (`kind` is `required` or
/// `forbidden`, then `file`, `code`, `why`), so that two pull requests that pin lines never edit the same lines. A pull request that adds rows adds a file of its
/// own. The test lists the folder, so a file is collected by being there; a file that cannot be read as rows, or one that is not a row file, fails it.
@Suite("The app wires the desk, the inbox and the sign-in")
struct DeskWiringGuardTests {
    struct Row: Decodable, Equatable {
        enum Kind: String, Decodable { case required, forbidden }
        let kind: Kind
        let file: String
        let code: String
        let why: String
    }

    /// What the files of the folder hold: the rows, the files they came from, and what is wrong with a file.
    struct Collection: Equatable {
        var rows: [Row] = []
        var collected: [String] = []
        var problems: [String] = []
    }

    private static func rootURL(from file: String = #filePath) -> URL {
        var url = URL(fileURLWithPath: file)
        for _ in 0..<4 { url.deleteLastPathComponent() }
        return url
    }

    private static let rowsFolder = "AgencyKit/GuardRows/DeskWiring"

    private static func read(_ path: String) throws -> String {
        TicketsScreenGuardTests.code(try String(contentsOf: rootURL().appendingPathComponent(path), encoding: .utf8))
    }

    /// The rows of every file of the folder, by the name of the file and its text.
    static func collect(_ files: [String: String]) -> Collection {
        var collection = Collection()
        for name in files.keys.sorted() {
            guard name.hasSuffix(".jsonl") else {
                collection.problems.append("\(name): not a row file (a row file ends in .jsonl)")
                continue
            }
            let found = parseRows(in: name, text: files[name] ?? "", problems: &collection.problems)
            if found.isEmpty { collection.problems.append("\(name): holds no row") }
            collection.rows += found
            collection.collected.append(name)
        }
        return collection
    }

    private static func parseRows(in name: String, text: String, problems: inout [String]) -> [Row] {
        var rows: [Row] = []
        for (index, line) in text.split(separator: "\n", omittingEmptySubsequences: true).enumerated() {
            guard let row = try? JSONDecoder().decode(Row.self, from: Data(line.utf8)) else {
                problems.append("\(name): line \(index + 1) is not a row (kind, file, code, why)")
                continue
            }
            if row.file.isEmpty || row.code.isEmpty || row.why.isEmpty { problems.append("\(name): line \(index + 1) has an empty file, code or why") }
            rows.append(row)
        }
        return rows
    }

    /// The names and texts of the files in the folder; a name that begins with a dot is the system's, not a row file.
    private static func folderFiles() throws -> [String: String] {
        let folder = rootURL().appendingPathComponent(rowsFolder)
        var files: [String: String] = [:]
        for name in try FileManager.default.contentsOfDirectory(atPath: folder.path) where !name.hasPrefix(".") {
            files[name] = (try? String(contentsOf: folder.appendingPathComponent(name), encoding: .utf8)) ?? ""
        }
        return files
    }

    static func found(_ rows: [Row], in files: [String: String]) -> [String] {
        rows.filter { $0.kind == .forbidden && (files[$0.file] ?? "").contains($0.code) }.map { "\($0.file): \($0.code) (\($0.why))" }
    }

    static func missing(_ rows: [Row], in files: [String: String]) -> [String] {
        rows.filter { $0.kind == .required && !(files[$0.file] ?? "").contains($0.code) }.map { "\($0.file): \($0.code) (\($0.why))" }
    }

    private static func sources(of rows: [Row]) throws -> [String: String] {
        var files: [String: String] = [:]
        for path in Set(rows.map(\.file)) { files[path] = try read(path) }
        return files
    }

    @Test("every file of the folder is collected, and each holds rows")
    func everyFileIsCollected() throws {
        let files = try Self.folderFiles()
        let collection = Self.collect(files)
        #expect(!files.isEmpty, "the folder of row files has no file")
        #expect(collection.problems.isEmpty, Comment(rawValue: collection.problems.joined(separator: "\n")))
        #expect(collection.collected == files.keys.sorted(), "a file of the folder was not collected")
        let kinds = Set(collection.rows.map(\.kind))
        #expect(kinds == [.required, .forbidden], "the folder holds required rows and forbidden rows")
    }

    @Test("every line that connects the desk, the inbox and the sign-in is in the app")
    func wired() throws {
        let rows = Self.collect(try Self.folderFiles()).rows
        let missing = Self.missing(rows, in: try Self.sources(of: rows))
        #expect(missing.isEmpty, Comment(rawValue: missing.joined(separator: "\n")))
    }

    @Test("no line that an explanation, a decision or a team scope must not have comes back")
    func forbiddenAbsent() throws {
        let rows = Self.collect(try Self.folderFiles()).rows
        let found = Self.found(rows, in: try Self.sources(of: rows))
        #expect(found.isEmpty, Comment(rawValue: found.joined(separator: "\n")))
    }

    private static func line(_ kind: String, _ code: String) -> String {
        "{\"kind\":\"\(kind)\",\"file\":\"a.swift\",\"code\":\"\(code)\",\"why\":\"w\"}\n"
    }

    @Test("the collection takes the rows of every file, and names a file that cannot be read as rows")
    func collectSees() {
        let two = Self.collect(["one.jsonl": Self.line("required", "x"), "two.jsonl": Self.line("forbidden", "y")])
        #expect(two.rows.map(\.code) == ["x", "y"], "the rows of both files are collected")
        #expect(two.collected == ["one.jsonl", "two.jsonl"] && two.problems.isEmpty)
        #expect(!Self.collect(["notes.txt": Self.line("required", "x")]).problems.isEmpty, "a file that is not a row file fails")
        #expect(!Self.collect(["empty.jsonl": ""]).problems.isEmpty, "a file with no row fails")
        #expect(!Self.collect(["bad.jsonl": "not json\n"]).problems.isEmpty, "a line that is not a row fails")
        #expect(!Self.collect(["kind.jsonl": Self.line("maybe", "x")]).problems.isEmpty, "a kind that is neither required nor forbidden fails")
        #expect(!Self.collect(["blank.jsonl": Self.line("required", "")]).problems.isEmpty, "a row with no code fails")
    }

    @Test("the scan sees a file that misses a line and a file that has a banned one, and not a line in a comment")
    func scanSees() {
        let required = Row(kind: .required, file: "a.swift", code: "need(1)", why: "w")
        let banned = Row(kind: .forbidden, file: "b.swift", code: "ban(2)", why: "w")
        let rows = [required, banned]
        #expect(Self.missing(rows, in: ["a.swift": "need(1)", "b.swift": ""]).isEmpty)
        #expect(Self.missing(rows, in: ["a.swift": ""]).contains { $0.contains(required.code) }, "a file without the line misses it")
        #expect(Self.missing(rows, in: ["a.swift": TicketsScreenGuardTests.code("// " + required.code)]).contains { $0.contains(required.code) }, "a line in a comment is not the line")
        #expect(Self.found(rows, in: ["b.swift": TicketsScreenGuardTests.code(banned.code)]).count == 1)
        #expect(Self.found(rows, in: ["b.swift": TicketsScreenGuardTests.code("// " + banned.code)]).isEmpty, "a comment is not the line")
    }
}
