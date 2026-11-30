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

    /// The words of the web's Japanese inbox file.
    static func inbox(from file: String = #filePath) throws -> WebWords { try named("inbox", from: file) }

    /// The words of one of the web's Japanese files (`web/src/i18n/ja/<name>.ts`).
    static func named(_ name: String, from file: String = #filePath) throws -> WebWords {
        var url = URL(fileURLWithPath: file)
        for _ in 0..<6 { url.deleteLastPathComponent() }
        return try WebWords(source: String(contentsOf: url.appendingPathComponent("web/src/i18n/ja/\(name).ts"), encoding: .utf8))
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

    /// The word at `path` ("kinds.all"), with each hole of an arrow function filled in order.
    func text(_ path: String, _ arguments: String...) -> String? { text(path, arguments) }

    func text(_ path: String, _ arguments: [String]) -> String? {
        guard let entry = entries[path] else { return nil }
        var result = entry.template
        for (name, value) in zip(entry.parameters, arguments) { result = result.replacingOccurrences(of: "${\(name)}", with: value) }
        return result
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

        mutating func object(path: [String], into found: inout [String: Entry]) throws {
            guard current == "{" else { throw ReadError.unexpected("expected {", at: pos) }
            pos += 1
            while true {
                space()
                if current == "}" { pos += 1; return }
                let isQuoted = current == "'"
                guard let key = isQuoted ? try literal() : identifier() else { throw ReadError.unexpected("expected a key", at: pos) }
                space()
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
                    space()
                    guard skip(exact: "=>") else { throw ReadError.unexpected("expected =>", at: pos) }
                    space()
                    if current == "(" {
                        // A word that depends on its numbers (`count === 1 ? … : …`) is two words, which this reading does not tell apart.
                        try skipBalanced(open: "(", close: ")")
                    } else {
                        found[here.joined(separator: ".")] = Entry(parameters: parameters, template: try literal())
                    }
                } else {
                    found[here.joined(separator: ".")] = Entry(parameters: [], template: try literal())
                }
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
                text.unicodeScalars.append(c)
                pos += 1
            }
            throw ReadError.unexpected("a string that does not end", at: pos)
        }
    }
}
