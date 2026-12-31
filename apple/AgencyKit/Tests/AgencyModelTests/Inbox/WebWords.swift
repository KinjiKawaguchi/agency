import Foundation

/// The web's words of one file (`web/src/i18n/ja/inbox.ts`), read as written: a string is a word, and an arrow function that returns a template is a word with
/// holes, filled by `text(_:_:)` from the names of its parameters. Only what the web's inbox words use is read (objects, strings, templates, arrow functions); anything
/// else is a failure of the reading and stops the test, so that a new form of word is looked at when it is first written.
struct WebWords {
    struct Entry: Equatable {
        let parameters: [String]
        let template: String
    }

    let entries: [String: Entry]

    enum ReadError: Error, CustomStringConvertible {
        case unexpected(String, at: Int)
        var description: String {
            switch self {
            case .unexpected(let what, let at): "web words: \(what) at offset \(at)"
            }
        }
    }

    /// The web's Japanese inbox words, including the labels shared with the frame.
    static func inbox(from file: String = #filePath) throws -> WebWords { try named("inbox", from: file) }

    /// The words of one of the web's Japanese files (`web/src/i18n/ja/<name>.ts`).
    static func named(_ name: String, from file: String = #filePath) throws -> WebWords {
        var url = URL(fileURLWithPath: file)
        for _ in 0..<6 { url.deleteLastPathComponent() }
        let source = try String(contentsOf: url.appendingPathComponent("web/src/i18n/ja/\(name).ts"), encoding: .utf8)
        let words = try WebWords(source: source)
        guard name == "inbox" else { return words }
        return try WebWords(inbox: words, desk: named("desk", from: file), parts: [
            named("requestText", from: file), named("nativeInbox", from: file),
        ])
    }

    init(source: String) throws {
        var reader = Reader(chars: Array(source.unicodeScalars))
        // Everything before the first `= {` is the file's own header (comments, imports, the type it must have).
        guard reader.skip(past: "= {") else { throw ReadError.unexpected("no object", at: 0) }
        reader.pos -= 1
        var found: [String: Entry] = [:]
        try reader.object(path: [], into: &found)
        entries = found
    }

    /// Match the native inbox export, including the frame, the list and the open request.
    init(inbox: WebWords, desk: WebWords, parts: [WebWords]) throws {
        let prefix = "inbox."
        let shared = desk.entries.filter { $0.key.hasPrefix(prefix) }
        guard !shared.isEmpty, !inbox.entries.isEmpty, !parts.isEmpty, parts.allSatisfy({ !$0.entries.isEmpty }) else {
            throw ReadError.unexpected("missing inbox words", at: 0)
        }
        let frame = shared.map { (String($0.key.dropFirst(prefix.count)), $0.value) }
        let requestWords = parts.flatMap { $0.entries.map { ($0.key, $0.value) } }
        entries = try inbox.entries.merging(frame + requestWords) { _, _ in
            throw ReadError.unexpected("duplicate inbox word", at: 0)
        }
    }

    /// The word at `path` ("kinds.all"), with each hole of an arrow function filled in order.
    func text(_ path: String, _ arguments: String...) -> String? { text(path, arguments) }

    func text(_ path: String, _ arguments: [String]) -> String? {
        guard let entry = entries[path] else { return nil }
        var result = entry.template
        for (name, value) in zip(entry.parameters, arguments) {
            // A list that the word joins with the Japanese comma is given already joined.
            result = result.replacingOccurrences(of: "${\(name)}", with: value).replacingOccurrences(of: "${\(name).join('、')}", with: value)
        }
        return result
    }

    /// Where the app's words differ from the web's, one line each: a word the app says that is not the web's, and a key the app compares that the web does not have (a key
    /// misspelled, or a word the web dropped). A word the web has that the app does not compare is not a difference: the app has not drawn it, and the part that draws it
    /// compares it (so a change of the web's words alone never fails the app's tests).
    func mismatches(_ pairs: [(key: String, args: [String], app: String)]) -> [String] {
        pairs.compactMap { key, args, app in
            guard let word = text(key, args) else { return "\(key): the web has no such word" }
            return app == word ? nil : "\(key): the app says \(app), the web says \(word)"
        }
    }

    // MARK: Reading

    private struct Reader {
        let chars: [Unicode.Scalar]
        var pos = 0

        init(chars: [Unicode.Scalar]) { self.chars = chars }

        var current: Unicode.Scalar? { pos < chars.count ? chars[pos] : nil }

        mutating func skip(past marker: String) -> Bool {
            let target = Array(marker.unicodeScalars)
            while pos + target.count <= chars.count {
                if Array(chars[pos..<pos + target.count]) == target { pos += target.count; return true }
                pos += 1
            }
            return false
        }

        mutating func space() {
            while let c = current {
                if c == " " || c == "\n" || c == "\t" || c == "," { pos += 1 } else if c == "/", pos + 1 < chars.count, chars[pos + 1] == "/" {
                    while let d = current, d != "\n" { pos += 1 }
                } else { break }
            }
        }

        /// Copies a `${…}` of a template as written, the strings and templates inside it too.
        mutating func hole(into text: inout String) throws {
            var depth = 0
            while let c = current {
                if c == "'" || c == "`" || c == "\"" {
                    text.unicodeScalars.append(c)
                    text += try literal()
                    text.unicodeScalars.append(c)
                    continue
                }
                text.unicodeScalars.append(c)
                pos += 1
                if c == "{" { depth += 1 } else if c == "}" { depth -= 1; if depth == 0 { return } }
            }
            throw ReadError.unexpected("a hole that does not end", at: pos)
        }

        /// Spaces and line ends, and not the comma that ends a key.
        mutating func skipBlank() {
            while let c = current, c == " " || c == "\n" || c == "\t" { pos += 1 }
        }

        /// `(condition ? 'a' : 'b')` as its two strings, or, when it is not of that shape, stepped over as a whole.
        mutating func ternary() throws -> (String, String)? {
            let start = pos
            pos += 1
            while let c = current, c != "?", c != ")", c != "'", c != "`", c != "\"" { pos += 1 }
            if current == "?" {
                pos += 1
                skipBlank()
                if let first = try? literal() {
                    skipBlank()
                    if current == ":" {
                        pos += 1
                        skipBlank()
                        if let second = try? literal() {
                            skipBlank()
                            if current == ")" { pos += 1; return (first, second) }
                        }
                    }
                }
            }
            pos = start
            try skipBalanced(open: "(", close: ")")
            return nil
        }

        mutating func object(path: [String], into found: inout [String: Entry]) throws {
            guard current == "{" else { throw ReadError.unexpected("expected {", at: pos) }
            pos += 1
            while true {
                space()
                if current == "}" { pos += 1; return }
                let isQuoted = current == "'"
                guard let key = isQuoted ? try literal() : identifier() else { throw ReadError.unexpected("expected a key", at: pos) }
                skipBlank()
                // A key with no value (`inbox,`) is a word file imported and put here: it is not read.
                if current == "," || current == "}" { continue }
                guard current == ":" else { throw ReadError.unexpected("expected : after \(key)", at: pos) }
                pos += 1
                space()
                let here = path + [key]
                if current == "{" {
                    try object(path: here, into: &found)
                } else if current == "[" {
                    // A list of pieces (a sentence around a command) is not a word to compare.
                    try skipBalanced(open: "[", close: "]")
                } else if current == "(" {
                    let parameters = try parameterList()
                    try arrow(parameters, at: here, into: &found)
                } else if let parameters = bareParameter() {
                    try arrow(parameters, at: here, into: &found)
                } else {
                    found[here.joined(separator: ".")] = Entry(parameters: [], template: try literal())
                }
            }
        }

        /// A single parameter written without parentheses (`amount => …`): its name, with the position just before `=>`; `nil`, and nothing consumed, when the value is not of that shape.
        mutating func bareParameter() -> [String]? {
            let start = pos
            guard let name = identifier() else { return nil }
            skipBlank()
            if skip(exact: "=>") { pos -= 2; return [name] }
            pos = start
            return nil
        }

        /// What follows an arrow function's parameters: `=> ` and its value as a word.
        mutating func arrow(_ parameters: [String], at here: [String], into found: inout [String: Entry]) throws {
            space()
            guard skip(exact: "=>") else { throw ReadError.unexpected("expected =>", at: pos) }
            space()
            if current == "(" {
                // A word that depends on a number (`count === 1 ? … : …`) is two words: the key with `.if` and `.else` after it.
                if let (first, second) = try ternary() {
                    found[here.joined(separator: ".") + ".if"] = Entry(parameters: parameters, template: first)
                    found[here.joined(separator: ".") + ".else"] = Entry(parameters: parameters, template: second)
                }
            } else if current == "{" {
                // A word made by a function with statements is not read: it is code.
                try skipBalanced(open: "{", close: "}")
            } else if let name = identifier() {
                // A word that is its parameter as it is (`(label) => label`): the hole is the whole of it.
                found[here.joined(separator: ".")] = Entry(parameters: parameters, template: "${\(name)}")
            } else {
                found[here.joined(separator: ".")] = Entry(parameters: parameters, template: try literal())
            }
        }

        /// Steps over a bracketed value, strings inside it included.
        mutating func skipBalanced(open: Unicode.Scalar, close: Unicode.Scalar) throws {
            var depth = 0
            while let c = current {
                if c == "'" || c == "`" || c == "\"" { _ = try literal(); continue }
                if c == open { depth += 1 } else if c == close { depth -= 1 }
                pos += 1
                if depth == 0 { return }
            }
            throw ReadError.unexpected("a bracket that does not close", at: pos)
        }

        mutating func skip(exact marker: String) -> Bool {
            let target = Array(marker.unicodeScalars)
            guard pos + target.count <= chars.count, Array(chars[pos..<pos + target.count]) == target else { return false }
            pos += target.count
            return true
        }

        mutating func identifier() -> String? {
            var text = ""
            while let c = current, c == "_" || c.properties.isAlphabetic || (!text.isEmpty && c.properties.numericType != nil) { text.unicodeScalars.append(c); pos += 1 }
            return text.isEmpty ? nil : text
        }

        mutating func parameterList() throws -> [String] {
            pos += 1
            var names: [String] = []
            while true {
                space()
                if current == ")" { pos += 1; return names }
                guard let name = identifier() else { throw ReadError.unexpected("expected a parameter", at: pos) }
                names.append(name)
                // A type after the name (`retry: string | null`) is not part of the word.
                if current == ":" { while let c = current, c != ",", c != ")" { pos += 1 } }
            }
        }

        /// A string in single quotes, or a template in backticks, as the text between them (an escaped quote or backslash is the character).
        mutating func literal() throws -> String {
            guard let quote = current, quote == "'" || quote == "`" || quote == "\"" else { throw ReadError.unexpected("expected a string", at: pos) }
            pos += 1
            var text = ""
            while let c = current {
                if c == "\\", pos + 1 < chars.count { text.unicodeScalars.append(chars[pos + 1]); pos += 2; continue }
                if c == quote { pos += 1; return text }
                // A hole of a template that holds code with strings of its own (`${a ? 'x' : `y`}`) is kept as written.
                if quote == "`", c == "$", pos + 1 < chars.count, chars[pos + 1] == "{" { try hole(into: &text); continue }
                text.unicodeScalars.append(c)
                pos += 1
            }
            throw ReadError.unexpected("a string that does not end", at: pos)
        }
    }
}
