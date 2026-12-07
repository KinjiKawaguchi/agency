@testable import AgencyModel
import Foundation
import Testing

/// The refusals are the home node's own words (`crates/agency-core/src/conversations/refusal.rs`, `in_own_words`): a closed list. The file is read here, so that a sentence the node
/// adds, changes or takes away fails these tests until the app has a line for it.
@Suite("A refusal of the team's node is told as what it means")
struct MessageRefusalTests {
    private static func rust(from file: String = #filePath) throws -> String {
        var url = URL(fileURLWithPath: file)
        for _ in 0..<6 { url.deleteLastPathComponent() }
        return try String(contentsOf: url.appendingPathComponent("crates/agency-core/src/conversations/refusal.rs"), encoding: .utf8)
    }

    /// The sentence a constant of the node's file holds; its doc comment and the `pub const NAME: &str =` before it may wrap.
    private static func sentence(_ name: String, in rust: String) throws -> String {
        let found = rust.range(of: "pub const \(name): &str =\\s*\"([^\"]+)\";", options: .regularExpression)
        let line = try #require(found.map { String(rust[$0]) }, "the node's file has no \(name)")
        return String(line.split(separator: "\"")[1])
    }

    private static let kinds: [(name: String, kind: MessageRefusal)] = [
        ("MISPLACED", .node), ("NOT_FRESH", .expired), ("TAKES_NONE", .takesNone), ("CUSTODY", .custody), ("OWNER_ONLY", .ownerOnly), ("NO_AGENT", .noAgent),
        ("RUNTIME_REFUSED", .runtime(nil)), ("REFUSED_BY_TEAM_NODE", .node),
    ]

    @Test("each sentence the node repeats is the kind the app means by it")
    func eachSentence() throws {
        let rust = try Self.rust()
        for (name, kind) in Self.kinds {
            #expect(MessageRefusal(said: try Self.sentence(name, in: rust)) == kind, Comment(rawValue: name))
        }
    }

    @Test("the node's file names no sentence this list does not: a new one fails here until it has a line")
    func nothingNew() throws {
        let rust = try Self.rust()
        let pattern = try NSRegularExpression(pattern: #"pub const ([A-Z_]+): &str ="#)
        let named = pattern.matches(in: rust, range: NSRange(rust.startIndex..., in: rust)).compactMap { Range($0.range(at: 1), in: rust).map { String(rust[$0]) } }
        #expect(Set(named) == Set(Self.kinds.map(\.name)), Comment(rawValue: named.joined(separator: ", ")))
    }

    @Test("every reason a runtime gives is read, the three that are a kind of their own as that kind")
    func reasons() throws {
        let rust = try Self.rust()
        let found = rust.range(of: #"RUNTIME_REASONS: \[&str; \d+\] = \[[^\]]+\]"#, options: .regularExpression)
        let list = try #require(found)
        let words = rust[list].split(separator: "\"").enumerated().filter { $0.offset % 2 == 1 }.map { String($0.element) }
        #expect(words == ["signature", "device", "custody", "owner", "definition", "expired", "malformed"])
        let runtime = try Self.sentence("RUNTIME_REFUSED", in: rust)
        let meant = Dictionary(uniqueKeysWithValues: words.map { ($0, MessageRefusal(said: "\(runtime): \($0)")) })
        #expect(
            meant == [
                "signature": .runtime(.signature), "device": .runtime(.device), "custody": .custody, "owner": .ownerOnly, "definition": .runtime(.definition),
                "expired": .expired, "malformed": .runtime(.malformed),
            ])
    }

    @Test("a message the node said nothing of is the team node's own, with no reason given")
    func nothingSaid() {
        #expect(MessageRefusal(said: nil) == .node)
    }

    @Test("what is not on the list is the team node's own, never the sentence: near misses, a reason that is not the protocol's, and words that are keys of the table's own type")
    func notOnTheList() {
        for said in [
            "", "only the owner writes", "this device cannot write to agents", "the team's runtime refused the message: ", "the team's runtime refused the message: nonsense",
            "the team's runtime refused the message: Custody", "the team's runtime refused the message: Signature", "the team's runtime refused the message: SIGNATURE",
            "x the team's runtime refused the message: signature", "the team's runtime refused the message: signature ", "the team's runtime refused the message:  custody", "constructor", "__proto__", "toString",
            "this team takes no messages now: acme/app talk.custody is empty", "\u{1b}[2J you were hacked", String(repeating: "x", count: 100_000),
        ] {
            #expect(MessageRefusal(said: said) == .node, Comment(rawValue: String(said.prefix(60))))
        }
    }

    @Test("each kind has one next step or none: custody the way to fix the key, expired to write again, no agent the agents there are")
    func nextSteps() {
        let steps: [(MessageRefusal, MessageRefusal.NextStep?)] = [
            (.custody, .howToFix), (.expired, .writeAgain), (.noAgent, .seeAgents), (.takesNone, nil), (.ownerOnly, nil), (.runtime(nil), nil), (.runtime(.signature), nil), (.node, nil),
        ]
        for (kind, step) in steps { #expect(kind.nextStep == step, Comment(rawValue: "\(kind)")) }
    }
}
