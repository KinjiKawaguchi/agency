import Foundation

/// Finds the places in Swift source where a run can end in a trap, which is the app closing under the owner's hand: `try!`, `as!`, a forced unwrap (and an implicitly unwrapped
/// type, which is one at every use), `fatalError` and the preconditions, a process exit, and the unchecked casts, and four more that end the app when a number is not what the line
/// takes it for: a repeat count made by a subtraction (negative when the first number is smaller), `removeFirst` and `removeLast` (an empty list, or a count past its size),
/// `assumeIsolated` and `dispatchPrecondition` (the wrong thread), a `Character` made from a `String` (more or less than one character), and a read of an array by a number (`x[0]`, `x[2...]`, `x[..<4]`, `x[n.count - 1]`: past the end it ends the app). Comments and the text of strings are not code and are blanked first;
/// the code inside a string's `\( )` is.
struct NoTrapScanner {
    struct Finding: Equatable {
        let file: String
        let line: Int
        let kind: String
        /// The line as it is written, trimmed.
        let text: String
    }

    private static let words: [(kind: String, pattern: String)] = [
        ("try!", #"\btry!"#),
        ("as!", #"\bas!"#),
        ("fatalError", #"\bfatalError\b"#),
        ("precondition", #"\bprecondition(Failure)?\s*\("#),
        ("assert", #"\bassert(ionFailure)?\s*\("#),
        ("exit", #"\b(exit|abort)\s*\("#),
        ("unchecked", #"\b(unsafeBitCast|unowned|unsafelyUnwrapped)\b"#),
        ("repeat count", #"\brepeating:[^\n]*?\bcount:[^,)]*\S\s*-\s*\S"#),
        ("assumeIsolated", #"\b(assumeIsolated|dispatchPrecondition)\b"#),
        ("removeFirst/removeLast", #"\.remove(First|Last)\("#),
        ("Character(String)", #"\bCharacter\(String\("#),
        ("index", #"(?<=[\w)\]])\[\s*(\.\.<|\d+\s*(\.\.\.|\.\.<)|\d+\s*\]|[\w.]+\.count\s*-\s*\d+\s*\])"#),
    ]

    /// A `!` right after a name, a bracket or a closing generic: a forced unwrap, or the `!` of an implicitly unwrapped type. Not the `!=` of a comparison, and not the `!` of `try!` or
    /// `as!`, which are findings of their own.
    private static let postfixBang = #"(?<=[\w)\]>}])(?<!\btry)(?<!\bas)!(?!=)"#

    static func findings(in source: String, file: String) -> [Finding] {
        let code = blankedCode(of: source)
        let original = source.components(separatedBy: "\n")
        var found: [Finding] = []
        for (index, line) in code.components(separatedBy: "\n").enumerated() {
            var kinds = words.filter { matches($0.pattern, in: line) }.map(\.kind)
            if matches(postfixBang, in: line) { kinds.append("force unwrap") }
            let text = index < original.count ? original[index].trimmingCharacters(in: .whitespaces) : ""
            found += kinds.map { Finding(file: file, line: index + 1, kind: $0, text: text) }
        }
        return found
    }

    private static func matches(_ pattern: String, in line: String) -> Bool {
        guard let expression = try? NSRegularExpression(pattern: pattern) else { return false }
        return expression.firstMatch(in: line, range: NSRange(line.startIndex..., in: line)) != nil
    }

    // MARK: Blanking comments and the text of strings

    private enum Context {
        /// Code; inside a string's `\( )` it ends with the parenthesis that closes it.
        case code(parentheses: Int)
        case string(isMultiline: Bool, hashes: Int)
    }

    /// The source with each comment and the text of each string replaced by spaces, so that columns and lines stay the same.
    static func blankedCode(of source: String) -> String {
        let scalars = Array(source.unicodeScalars)
        var output: [Unicode.Scalar] = []
        var stack: [Context] = [.code(parentheses: 0)]
        var index = 0
        func peek(_ offset: Int) -> Unicode.Scalar? { index + offset < scalars.count ? scalars[index + offset] : nil }
        func blank(_ count: Int) {
            for _ in 0..<count where index < scalars.count {
                output.append(scalars[index] == "\n" ? "\n" : " ")
                index += 1
            }
        }
        func hashes(from offset: Int) -> Int {
            var count = 0
            while peek(offset + count) == "#" { count += 1 }
            return count
        }
        while index < scalars.count {
            let scalar = scalars[index]
            switch stack[stack.count - 1] {
            case .code(let parentheses):
                if scalar == "/", peek(1) == "/" {
                    while index < scalars.count, scalars[index] != "\n" { blank(1) }
                } else if scalar == "/", peek(1) == "*" {
                    var depth = 0
                    repeat {
                        if peek(0) == "/", peek(1) == "*" { depth += 1; blank(2) } else if peek(0) == "*", peek(1) == "/" { depth -= 1; blank(2) } else { blank(1) }
                    } while depth > 0 && index < scalars.count
                } else if scalar == "#" || scalar == "\"" {
                    let count = hashes(from: 0)
                    if peek(count) == "\"" {
                        let isMultiline = peek(count + 1) == "\"" && peek(count + 2) == "\""
                        blank(count + (isMultiline ? 3 : 1))
                        stack.append(.string(isMultiline: isMultiline, hashes: count))
                    } else {
                        output.append(scalar)
                        index += 1
                    }
                } else {
                    if scalar == "(", parentheses > 0 { stack[stack.count - 1] = .code(parentheses: parentheses + 1) }
                    if scalar == ")", parentheses > 0 {
                        if parentheses == 1 { stack.removeLast(); blank(1); continue }
                        stack[stack.count - 1] = .code(parentheses: parentheses - 1)
                    }
                    output.append(scalar)
                    index += 1
                }
            case .string(let isMultiline, let count):
                if scalar == "\\", hashes(from: 1) >= count {
                    if peek(1 + count) == "(" {
                        blank(2 + count)
                        stack.append(.code(parentheses: 1))
                    } else {
                        blank(2 + count)
                    }
                } else if scalar == "\"", closes(at: index, in: scalars, isMultiline: isMultiline, hashes: count) {
                    blank((isMultiline ? 3 : 1) + count)
                    stack.removeLast()
                } else if scalar == "\n", !isMultiline {
                    output.append("\n")
                    index += 1
                    stack.removeLast()
                } else {
                    blank(1)
                }
            }
        }
        var text = String.UnicodeScalarView()
        text.append(contentsOf: output)
        return String(text)
    }

    private static func closes(at index: Int, in scalars: [Unicode.Scalar], isMultiline: Bool, hashes: Int) -> Bool {
        let quotes = isMultiline ? 3 : 1
        guard index + quotes + hashes <= scalars.count else { return false }
        return scalars[index..<index + quotes].allSatisfy { $0 == "\"" } && scalars[index + quotes..<index + quotes + hashes].allSatisfy { $0 == "#" }
    }
}
