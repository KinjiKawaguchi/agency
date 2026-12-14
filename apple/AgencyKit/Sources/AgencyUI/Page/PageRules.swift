import Foundation

/// The rules of the content blocker of a page that runs its scripts: every load is blocked, and then `data:` and `blob:` loads (what a page carries in itself) and the relay's two files are let
/// through again. `ignore-previous-rules` undoes the rules above it, so the block comes first.
///
/// WebKit's content blocker reads a regular expression without alternation or groups (`(html|js)` fails to compile: "Disjunctions are not supported yet"), so each file of the relay is a rule of
/// its own, made from the table of files the scheme handler answers (`PageRelayFiles.types`): the list and the handler cannot name different files. A list that does not compile is no list, and
/// no view is made without one.
enum PageRules {
    struct Rule: Codable, Equatable {
        struct Trigger: Codable, Equatable {
            let filter: String
            enum CodingKeys: String, CodingKey { case filter = "url-filter" }
        }

        struct Action: Codable, Equatable { let type: String }

        let trigger: Trigger
        let action: Action

        init(filter: String, action type: String) {
            trigger = Trigger(filter: filter)
            action = Action(type: type)
        }
    }

    static let block = "block"
    static let allow = "ignore-previous-rules"

    /// `^agency-page://relay/frame/page\.js$`: the address of one file, each character as itself.
    static func filter(forPath path: String) -> String {
        let address = "\(PageRelayFiles.scheme)://\(PageRelayFiles.host)\(path)"
        var escaped = ""
        for character in address {
            if metacharacters.contains(character) { escaped.append("\\") }
            escaped.append(character)
        }
        return "^" + escaped + "$"
    }

    private static let metacharacters: Set<Character> = ["\\", "^", "$", ".", "|", "?", "*", "+", "(", ")", "[", "]", "{", "}"]

    static var rules: [Rule] {
        [Rule(filter: ".*", action: block), Rule(filter: "^data:", action: allow), Rule(filter: "^blob:", action: allow)]
            + PageRelayFiles.types.keys.sorted().map { Rule(filter: filter(forPath: $0), action: allow) }
    }

    /// The list as the content blocker reads it; `nil` when it cannot be written, which is no list.
    static var json: String? {
        let encoder = JSONEncoder()
        encoder.outputFormatting = [.sortedKeys, .withoutEscapingSlashes]
        return (try? encoder.encode(rules)).flatMap { String(data: $0, encoding: .utf8) }
    }
}
