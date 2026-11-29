import Foundation
import Testing

/// Every signature of the device's key is confirmed by the person at the time it is asked for. A context that lets an unlock from the last seconds stand in
/// for the confirmation would let a signature happen with no sheet, so the key's context must never be given a reuse duration; and a context that was
/// evaluated once stays unlocked until it is invalidated, so none may be kept and used again: the one `LAContext` of the app is made inside `signEach`, for
/// each call. No test on Linux compiles the app target, so the source is read here, as `TalkWiringGuardTests` does.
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

    private static let signer = "Shared/Native/SecureEnclaveSigner.swift"
    private static let context = "LAContext"
    private static let freshContext = "let context = LAContext()"

    /// What is wrong with how the sources make a context: there is exactly one mention of it, it is `let context = LAContext()`, and it is inside
    /// `signEach` of the signer, so that every call has a context of its own that no earlier confirmation has unlocked.
    static func contextProblems(in sources: [(path: String, code: String)]) -> [String] {
        let mentions = sources.flatMap { source in source.code.components(separatedBy: context).dropFirst().map { _ in source.path } }
        guard mentions == [signer] else { return ["`\(context)` is mentioned in \(mentions), not once in \(signer)"] }
        guard let code = sources.first(where: { $0.path == signer })?.code, let start = code.range(of: "func signEach(") else {
            return ["the signer has no `signEach`"]
        }
        return code[start.upperBound...].contains(freshContext) ? [] : ["the context is not made by `\(freshContext)` inside `signEach`"]
    }

    @Test("the one context of the app is made fresh inside signEach, and none is kept to be used again")
    func freshContextOnly() {
        let problems = Self.contextProblems(in: Self.sources())
        #expect(problems.isEmpty, Comment(rawValue: problems.joined(separator: "\n")))
    }

    @Test("the scan sees a second context, a shared one, one made outside signEach, none, and not a comment about one")
    func contextScanSees() {
        func code(_ text: String) -> String { TicketsScreenGuardTests.code(text) }
        let good = code("""
        func sign(_ text: Data) { }
        func signEach(_ texts: [Data]) {
            let context = LAContext()
        }
        """)
        #expect(Self.contextProblems(in: [(Self.signer, good)]).isEmpty)
        #expect(!Self.contextProblems(in: [(Self.signer, good), ("Shared/Other.swift", code("let other = LAContext()"))]).isEmpty, "a second context")
        let shared = code("""
        private static let shared = LAContext()
        func signEach(_ texts: [Data]) {
            let context = SecureEnclaveSigner.shared
        }
        """)
        #expect(!Self.contextProblems(in: [(Self.signer, shared)]).isEmpty, "a context that is kept and used again")
        let outside = code("""
        let context = LAContext()
        func signEach(_ texts: [Data]) { }
        """)
        #expect(!Self.contextProblems(in: [(Self.signer, outside)]).isEmpty, "a context made outside signEach")
        #expect(!Self.contextProblems(in: [(Self.signer, code("func signEach(_ texts: [Data]) { }"))]).isEmpty, "no context at all")
        #expect(Self.contextProblems(in: [(Self.signer, code("// let c = LAContext()\n" + "func signEach(_ t: [Data]) {\n let context = LAContext()\n}"))]).isEmpty, "a comment is not a context")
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
