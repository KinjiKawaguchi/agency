import Foundation
import Testing

/// The alert strings of `apple/Shared/<language>.lproj/Localizable.strings`: the node names them
/// (`docs/protocol.md`, "Push") and the app ships them, in every language the app has.
@Suite("Push alert strings")
struct PushStringsTests {
    /// The strings the node names, and how many arguments each takes.
    static let expected: [String: Int] = [
        "PUSH_DEVICE_WAITING": 1, "PUSH_DEVICE_WAITING_NO_LABEL": 0,
        "PUSH_DECISION_REFUSED": 1, "PUSH_DECISION_REFUSED_NO_TITLE": 0,
        "PUSH_REQUEST_WAITING_HIDDEN": 0,
        "PUSH_AGENT_REPLIED": 1, "PUSH_AGENT_REPLIED_HIDDEN": 0,
        "PUSH_TEAM_NODE_GONE": 1, "PUSH_TEAM_NODE_GONE_MORE": 2,
        "PUSH_TEAM_NODE_BACK": 1, "PUSH_TEAM_NODE_BACK_MORE": 2,
        "PUSH_RULE_BROKEN": 1, "PUSH_RULE_BROKEN_HIDDEN": 0,
    ]

    private func entries(_ language: String) throws -> [String: String] {
        var url = URL(fileURLWithPath: #filePath)
        for _ in 0..<4 { url.deleteLastPathComponent() }
        url = url.appendingPathComponent("Shared/\(language).lproj/Localizable.strings")
        let text = try String(contentsOf: url, encoding: .utf8)
        var result: [String: String] = [:]
        for line in text.split(separator: "\n") where line.hasPrefix("\"") {
            let parts = line.split(separator: "\"", omittingEmptySubsequences: false).map(String.init)
            // "KEY" = "value";  ->  ["", KEY, " = ", value, ";"]
            guard parts.count == 5 else { continue }
            result[parts[1]] = parts[3]
        }
        return result
    }

    /// What each of the four cases of a team's node says in each language, for one team and for three on the node, as the node sends them
    /// (`loc-args`: the team's label, then how many teams wait on the node, or `<org>/<team>` when the label is not told).
    private static let teamNodeWords: [String: [String: String]] = [
        "en": [
            "PUSH_TEAM_NODE_GONE": "The node of team App has not answered for 24 hours",
            "PUSH_TEAM_NODE_GONE_MORE": "The node of team acme/app (3 teams in all) has not answered for 24 hours",
            "PUSH_TEAM_NODE_BACK": "The node of team App answers again",
            "PUSH_TEAM_NODE_BACK_MORE": "The node of team acme/app (3 teams in all) answers again",
        ],
        "ja": [
            "PUSH_TEAM_NODE_GONE": "チーム App のノードが 24 時間応答していません",
            "PUSH_TEAM_NODE_GONE_MORE": "チーム acme/app のノード（計 3 チーム）が 24 時間応答していません",
            "PUSH_TEAM_NODE_BACK": "チーム App のノードがまた応答しています",
            "PUSH_TEAM_NODE_BACK_MORE": "チーム acme/app のノード（計 3 チーム）がまた応答しています",
        ],
    ]

    @Test("a team's node, gone or back and for one team or several, reads as a sentence in each language", arguments: ["ja", "en"])
    func teamNodeCases(language: String) throws {
        let strings = try entries(language)
        for (key, want) in try #require(Self.teamNodeWords[language]) {
            let template = try #require(strings[key], "\(key) in \(language)")
            let args: [String] = template.components(separatedBy: "%@").count - 1 == 2 ? ["acme/app", "3"] : [key.hasSuffix("MORE") ? "acme/app" : "App"]
            #expect(String(format: template, arguments: args) == want, "\(key) in \(language)")
        }
        #expect(Set(Self.teamNodeWords[language]?.keys ?? [:].keys) == Set(Self.expected.keys.filter { $0.hasPrefix("PUSH_TEAM_NODE") }))
    }

    /// What a plugin's broken rule says in each language, for a unit named and for a node that hides titles: the sentences of `docs/protocol.md` ("Push") and the words the page gives its mark.
    private static let ruleWords: [String: [String: String]] = [
        "en": ["PUSH_RULE_BROKEN": "App is not keeping a rule", "PUSH_RULE_BROKEN_HIDDEN": "A rule is not kept"],
        "ja": ["PUSH_RULE_BROKEN": "App が決まりを守れていません", "PUSH_RULE_BROKEN_HIDDEN": "決まりを守れていません"],
    ]

    @Test("a broken rule reads as a sentence in each language, with the unit named and without it", arguments: ["ja", "en"])
    func ruleCases(language: String) throws {
        let strings = try entries(language)
        for (key, want) in try #require(Self.ruleWords[language]) {
            let template = try #require(strings[key], "\(key) in \(language)")
            #expect(String(format: template, arguments: key.hasSuffix("HIDDEN") ? [] : ["App"]) == want, "\(key) in \(language)")
        }
    }

    @Test("each language has exactly the strings the node names, each with the number of arguments it is sent", arguments: ["ja", "en"])
    func hasTheStrings(language: String) throws {
        let strings = try entries(language)
        #expect(Set(strings.keys) == Set(Self.expected.keys))
        for (key, count) in Self.expected {
            let placeholders = (strings[key] ?? "").components(separatedBy: "%@").count - 1
            #expect(placeholders == count, "\(key) in \(language) has \(placeholders) placeholders, the node sends \(count)")
        }
    }
}
