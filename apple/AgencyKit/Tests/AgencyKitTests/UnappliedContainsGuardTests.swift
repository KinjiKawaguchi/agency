import Foundation
import Testing

/// The 0.3.1 app ended at launch in `InboxList`: `InboxKind($0.group).map(group.kinds.contains)` passes the method `contains` of an array on without calling it, and the optimized
/// build read that array from nothing (`swift test` in the debug configuration never saw it; `swift test -c release` does). A closure over a local does the same thing and does not
/// take that path, so no source passes a `.contains` on unapplied.
@Suite("No source passes a contains on without calling it")
struct UnappliedContainsGuardTests {
    /// A `.contains` that is an argument by itself, as in `map(kinds.contains)` or `allSatisfy(set.contains)`, and not a call (`kinds.contains(x)`).
    static func unapplied(in text: String) -> [String] {
        guard let regex = try? NSRegularExpression(pattern: #"[(,]\s*[A-Za-z_][A-Za-z0-9_.]*\.contains\s*[),]"#) else { return [] }
        return text.split(separator: "\n", omittingEmptySubsequences: false).compactMap { line in
            let code = line.components(separatedBy: "//").first ?? ""
            let whole = NSRange(code.startIndex..., in: code)
            return regex.firstMatch(in: code, range: whole) == nil ? nil : String(line).trimmingCharacters(in: .whitespaces)
        }
    }

    private static func swiftFiles(from file: String = #filePath) -> [URL] {
        var root = URL(fileURLWithPath: file)
        for _ in 0..<4 { root.deleteLastPathComponent() }
        var found: [URL] = []
        for folder in ["AgencyKit/Sources", "Shared", "App", "Mac", "Widgets", "NotificationService"] {
            guard let walk = FileManager.default.enumerator(at: root.appendingPathComponent(folder), includingPropertiesForKeys: nil) else { continue }
            found += walk.compactMap { $0 as? URL }.filter { $0.pathExtension == "swift" }
        }
        return found
    }

    @Test("the app and the package pass no contains on unapplied")
    func none() throws {
        let files = Self.swiftFiles()
        #expect(files.count > 100, "the scan found the sources")
        for url in files {
            let text = try String(contentsOf: url, encoding: .utf8)
            #expect(Self.unapplied(in: text).isEmpty, "\(url.lastPathComponent): \(Self.unapplied(in: text))")
        }
    }

    @Test("the scan sees a contains passed on, and not one that is called")
    func scanSees() {
        #expect(Self.unapplied(in: "InboxKind(x).map(group.kinds.contains) == true").count == 1)
        #expect(Self.unapplied(in: "a.allSatisfy(set.contains)").count == 1)
        #expect(Self.unapplied(in: "f(a, set.contains, b)").count == 1)
        #expect(Self.unapplied(in: "items.filter { kinds.contains($0) }").isEmpty)
        #expect(Self.unapplied(in: "a.allSatisfy({ set.contains($0) })").isEmpty)
        #expect(Self.unapplied(in: "let ok = kinds.contains(.sign) ? a : b").isEmpty)
        #expect(Self.unapplied(in: "// map(kinds.contains) is the crash").isEmpty)
    }
}
