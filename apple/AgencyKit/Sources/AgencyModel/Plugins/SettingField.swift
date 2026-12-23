import AgencyAPI
import AgencyProtocol
import Foundation

/// One of a plugin's own settings, as the sheet's field for it holds it (the owner's mock, 「プラグインの設定」): what the plugin says it is (`describe`), what the owner typed, and the value
/// the node takes for it, checked against the spec as the node checks it (docs/protocol.md, "SettingSpec").
public struct SettingField: Equatable, Identifiable, Sendable {
    /// What a setting is: a text on one line, a URL, a whole number, lines (one value on each), or one of the words the plugin lists.
    public enum Kind: Equatable, Sendable { case text, url, integer, lines, choice }

    /// Why what was typed is not taken.
    public enum Problem: Error, Equatable, Sendable {
        case tooLong, notOneLine, hidden, notWhole, notAURL, tooManyLines, notAChoice
    }

    static let maxCharacters = 200
    static let maxLines = 50
    static let maxDigits = 9
    static let maxURLCharacters = 2_048

    public let name: String
    public let label: String
    public let kind: Kind
    /// What a `choice` is one of.
    public let choices: [String]
    /// The value the plugin gives when the owner gives none, as it is written in the field; `nil` when there is none (and for lines, which have no one-line form).
    public let standing: String?
    /// What the owner typed: empty for none given.
    public var entry: String
    /// The value the node holds for the owner, and what was in the field when the sheet opened: a field left as it was sends the value as it was held.
    private let held: SettingValue?
    private let opened: String

    public var id: String { name }

    /// The field of a setting the sheet can edit, or `nil` for one it cannot (a kind this release does not know: its held value is sent back as it was).
    init?(spec: SettingSpec, held: SettingValue?) {
        guard let kind = Self.kind(of: spec.kind) else { return nil }
        (name, label, self.kind, choices) = (spec.name, spec.label, kind, spec.choices)
        standing = kind == .lines ? nil : spec.defaultValue.flatMap { Self.text(of: $0, kind: kind) }.map(NodeLabel.shown)
        let shown = held.flatMap { Self.text(of: $0, kind: kind) } ?? ""
        (entry, opened, self.held) = (shown, shown, held)
    }

    private static func kind(of word: String) -> Kind? {
        switch word {
        case "text": .text
        case "url": .url
        case "integer": .integer
        case "lines": .lines
        case "choice": .choice
        default: nil
        }
    }

    /// A value in the form the field of its kind shows it: `nil` for one of another form (a number in a text's place) and for lines in the one-line form of a default.
    private static func text(of value: SettingValue, kind: Kind) -> String? {
        switch (value, kind) {
        case (.text(let text), .text), (.text(let text), .url), (.text(let text), .choice): text
        case (.integer(let number), .integer): String(number)
        case (.lines(let lines), .lines): lines.joined(separator: "\n")
        default: nil
        }
    }

    /// What the field says to send: the value typed, `nil` for none (the plugin's default then applies), or why what was typed is not taken. A field left as it was sends what was held.
    public var value: Result<SettingValue?, Problem> {
        if entry == opened { return .success(held) }
        switch kind {
        case .text: return Self.text(entry).map { $0.map(SettingValue.text) }
        case .url: return Self.url(entry).map { $0.map(SettingValue.text) }
        case .integer: return Self.integer(LimitEntry.normalized(entry))
        case .lines: return Self.lines(entry)
        case .choice: return Self.choice(entry, among: choices)
        }
    }

    /// Why what was typed is not taken, or `nil` when it is, or when nothing is typed.
    public var problem: Problem? {
        if case .failure(let problem) = value { problem } else { nil }
    }

    /// How many lines are typed, for the count the field of lines shows: those that are not blank.
    public var lineCount: Int { Self.linesOf(entry).count }

    // MARK: Checking what was typed

    private static func text(_ entry: String) -> Result<String?, Problem> {
        let typed = entry.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !typed.isEmpty else { return .success(nil) }
        if typed.contains(where: \.isNewline) { return .failure(.notOneLine) }
        if NodeLabel.hasHidden(typed) { return .failure(.hidden) }
        return typed.unicodeScalars.count <= maxCharacters ? .success(typed) : .failure(.tooLong)
    }

    /// `https` with a host, no user information, no space, and at most 2,048 characters.
    private static func url(_ entry: String) -> Result<String?, Problem> {
        let typed = entry.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !typed.isEmpty else { return .success(nil) }
        guard typed.unicodeScalars.count <= maxURLCharacters, !typed.contains(where: { $0.isWhitespace || $0.isNewline }), !NodeLabel.hasHidden(typed),
              let parts = URLComponents(string: typed), parts.scheme?.lowercased() == "https", let host = parts.host, !host.isEmpty,
              parts.user == nil, parts.password == nil
        else { return .failure(.notAURL) }
        return .success(typed)
    }

    /// A whole number of at most 9 digits, with a minus sign when it is negative.
    private static func integer(_ entry: String) -> Result<SettingValue?, Problem> {
        let typed = entry.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !typed.isEmpty else { return .success(nil) }
        let digits = typed.hasPrefix("-") ? String(typed.dropFirst()) : typed
        guard !digits.isEmpty, digits.count <= maxDigits, digits.allSatisfy({ $0.asciiValue.map { (48...57).contains($0) } ?? false }), let number = Int(typed) else {
            return .failure(.notWhole)
        }
        return .success(.integer(number))
    }

    /// One of the words the plugin lists, or none (the plugin's default then applies).
    private static func choice(_ entry: String, among choices: [String]) -> Result<SettingValue?, Problem> {
        if entry.isEmpty { return .success(nil) }
        return choices.contains(entry) ? .success(.text(entry)) : .failure(.notAChoice)
    }

    private static func linesOf(_ entry: String) -> [String] {
        entry.split(whereSeparator: \.isNewline).map { $0.trimmingCharacters(in: .whitespaces) }.filter { !$0.isEmpty }
    }

    /// At most 50 lines of at most 200 characters, the blank ones left out; none typed is none given.
    private static func lines(_ entry: String) -> Result<SettingValue?, Problem> {
        let lines = linesOf(entry)
        guard !lines.isEmpty else { return .success(nil) }
        guard lines.count <= maxLines else { return .failure(.tooManyLines) }
        for line in lines {
            if NodeLabel.hasHidden(line) { return .failure(.hidden) }
            if line.unicodeScalars.count > maxCharacters { return .failure(.tooLong) }
        }
        return .success(.lines(lines))
    }
}
