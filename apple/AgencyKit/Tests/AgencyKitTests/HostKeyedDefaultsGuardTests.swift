import Foundation
import Testing

/// What the app keeps in its defaults for a home node is keyed by the node's host, and forgetting the node removes all of it: a default that stays would
/// come back when the node is added again (the note of the key last used would tell a new key that it is gone). The app target is not compiled on Linux, so the
/// sources are read here: every source that keeps a default under the host names its type in `HomeNodeSecrets.forget`.
@Suite("Forgetting a node leaves no default keyed by its host")
struct HostKeyedDefaultsGuardTests {
    private static let forgetting = "Shared/HomeNodeStore.swift"

    /// The types of the sources that keep a default under a key made with the host, and that source's path.
    static func hostKeyedDefaults(in sources: [(path: String, code: String)]) -> [(path: String, type: String)] {
        sources.compactMap { source in
            guard source.code.contains("UserDefaults"), source.code.contains("\\(host)") || source.code.contains("\\(self.host)") else { return nil }
            let words = source.code.split(whereSeparator: { !($0.isLetter || $0.isNumber || $0 == "_") }).map(String.init)
            let declared = zip(words, words.dropFirst()).first { ["struct", "enum", "class"].contains($0.0) }?.1
            return declared.map { (source.path, $0) }
        }
    }

    /// The host-keyed defaults whose type `HomeNodeSecrets.forget` does not call `forget(host: host)` on.
    static func notForgotten(in sources: [(path: String, code: String)]) -> [String] {
        guard let store = sources.first(where: { $0.path == forgetting })?.code,
              let start = store.range(of: "enum HomeNodeSecrets") else { return ["\(forgetting) has no HomeNodeSecrets"] }
        let body = String(store[start.lowerBound...]).split(whereSeparator: \.isWhitespace).joined(separator: " ")
        return hostKeyedDefaults(in: sources).map(\.type).filter { type in
            !body.contains("\(type).forget(host: host)") && !body.contains("\(type)().forget(host: host)")
        }
    }

    @Test("every default keyed by a host is forgotten with the node, and the scan finds the six that there are")
    func everyDefaultIsForgotten() {
        let sources = SignatureSheetGuardTests.sources()
        let found = Self.hostKeyedDefaults(in: sources).map(\.type).sorted()
        #expect(found.count >= 6 && found.contains("KeyNoteDefaults"), "the scan reads the defaults: \(found)")
        let missing = Self.notForgotten(in: sources)
        #expect(missing.isEmpty, "kept after the node is forgotten: \(missing)")
    }

    @Test("the scan sees a default that is not forgotten, and one that is")
    func scanSees() {
        let store = "enum HomeNodeSecrets { static func forget(host: String) { AStorage.forget(host: host) } }"
        let kept = "struct BStorage { func read(host: String) -> String? { UserDefaults.standard.string(forKey: \"b.\\(host)\") } }"
        let forgotten = "struct AStorage { func read(host: String) -> String? { UserDefaults.standard.string(forKey: \"a.\\(host)\") } }"
        let sources = [(Self.forgetting, store), ("Shared/A.swift", forgotten), ("Shared/B.swift", kept)]
        #expect(Self.notForgotten(in: sources) == ["BStorage"])
        #expect(Self.notForgotten(in: [(Self.forgetting, store), ("Shared/A.swift", forgotten)]).isEmpty)
        let noHost = "struct CStorage { func read() -> String? { UserDefaults.standard.string(forKey: \"c\") } }"
        #expect(Self.notForgotten(in: sources + [("Shared/C.swift", noHost)]) == ["BStorage"], "a default with no host is not the node's")
    }
}
