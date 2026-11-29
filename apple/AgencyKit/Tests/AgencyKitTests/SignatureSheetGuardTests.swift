import Foundation
import Testing

/// Every signature of the device's key is confirmed by the person at the time it is asked for. A context that lets an unlock from the last seconds stand in
/// for the confirmation would let a signature happen with no sheet, so the key's context must never be given a reuse duration. No test on Linux compiles the
/// app target, so the source is read here, as `TalkWiringGuardTests` does.
@Suite("A signature shows the sheet")
struct SignatureSheetGuardTests {
    private static let property = "AllowableReuseDuration"
    private static let directories = ["Shared", "App", "Mac", "Widgets", "NotificationService", "AgencyKit/Sources"]

    private static func root(from file: String = #filePath) -> URL {
        var url = URL(fileURLWithPath: file)
        for _ in 0..<4 { url.deleteLastPathComponent() }
        return url
    }

    /// Every Swift source of the app, with the comments' lines left out.
    private static func sources() -> [(path: String, code: String)] {
        let base = root()
        return directories.flatMap { directory -> [(String, String)] in
            let url = base.appendingPathComponent(directory)
            guard let files = FileManager.default.enumerator(at: url, includingPropertiesForKeys: nil) else { return [] }
            return files.compactMap { $0 as? URL }.filter { $0.pathExtension == "swift" }.compactMap { file in
                (try? String(contentsOf: file, encoding: .utf8)).map { (file.path.replacingOccurrences(of: base.path + "/", with: ""), TicketsScreenGuardTests.code($0)) }
            }
        }
    }

    static func offenders(in sources: [(path: String, code: String)]) -> [String] {
        sources.filter { $0.code.contains(property) }.map(\.path)
    }

    @Test("no source of the app gives a context a duration for which an earlier unlock is reused")
    func noReuse() {
        let sources = Self.sources()
        #expect(sources.contains { $0.path.hasSuffix("SecureEnclaveSigner.swift") }, "the scan reads the signer")
        #expect(Self.offenders(in: sources).isEmpty, Comment(rawValue: "a reuse duration: \(Self.offenders(in: sources))"))
    }

    @Test("the scan sees the line, and not a comment about it")
    func scanSees() {
        let line = "context.touchIDAuthentication\(Self.property) = 10"
        #expect(Self.offenders(in: [("a.swift", TicketsScreenGuardTests.code(line))]) == ["a.swift"])
        #expect(Self.offenders(in: [("a.swift", TicketsScreenGuardTests.code("// \(line)"))]).isEmpty)
        #expect(Self.offenders(in: [("a.swift", TicketsScreenGuardTests.code("let context = LAContext()"))]).isEmpty)
    }
}
