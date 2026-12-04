import Foundation

/// A label the node gives (an org's, a team's, a member's, a KPI's, a device's, whom a request is answered for) is shown with the
/// characters that can reorder or hide what is around it replaced by `?`: a bidirectional override in a label can reorder the line
/// it sits on, on the screen where the owner decides, as it can in a terminal. The node refuses them in a new label and prints an older
/// one's as `?` in its own text; a label stored before that can still hold them, and every client shows a label with the same set
/// replaced. That set is the control characters (Unicode category Cc), the line and paragraph separators (U+2028, U+2029), the bidirectional
/// controls (U+061C, U+200E, U+200F, U+202A to U+202E, U+2066 to U+2069), and the format characters (Cf) that are invisible or change how a
/// line is laid out: the soft hyphen (U+00AD), U+180E, U+2060 to U+206F, the zero-width space (U+200B), the byte order mark (U+FEFF),
/// U+FFF9 to U+FFFB, the language tag (U+E0001) and the tag characters (U+E0020 to U+E007F), which print as nothing. The zero-width joiner and
/// non-joiner and the format characters of a script's own text stay: they are part of how some scripts are written. The tag characters stay
/// only in the three subdivision flags that Unicode recommends (England, Scotland, Wales), each as its exact sequence (`keptSequences` of the
/// shared file): a text is read with those passed over whole, so a tag character next to a flag, or in it, is shown as `?` too.
/// `testdata/label-hidden-chars.json` is the set.
public enum NodeLabel {
    /// `text` as it is shown: each character of the set above is a `?`, but those of a kept flag.
    public static func shown(_ text: String) -> String {
        marked(text, isKept: { _ in false })
    }

    /// `text` as a person reads a paragraph of it: the same set as `shown`, except that a line break, a carriage return and a tab stay, since a
    /// title's context, a message or a document is written in lines. A text from an agent can hold the same characters that reorder a label.
    public static func shownText(_ text: String) -> String {
        marked(text, isKept: { !isHiddenInText($0) })
    }

    /// The characters of `text` that are shown as `?`, in order, not counting those of a kept flag.
    public static func hidden(in text: String) -> [Unicode.Scalar] {
        judged(text).filter(\.isHidden).map(\.scalar)
    }

    /// Whether `text` holds a character that is shown as `?`, outside the kept flags.
    public static func hasHidden(_ text: String) -> Bool {
        judged(text).contains { $0.isHidden }
    }

    /// Whether a character of a text is shown as `?`: a character of a label's set, but not a tab, a line feed or a carriage return.
    public static func isHiddenInText(_ scalar: Unicode.Scalar) -> Bool {
        scalar.value != 0x09 && scalar.value != 0x0A && scalar.value != 0x0D && isHidden(scalar)
    }

    /// Whether a character of a label is shown as `?`, on its own: a tag character is, whatever is next to it. A text is judged with
    /// `hasHidden`, `hidden(in:)` and `shown`, which pass over the kept flags.
    public static func isHidden(_ scalar: Unicode.Scalar) -> Bool {
        switch scalar.value {
        case 0x00AD, 0x061C, 0x180E, 0x200B, 0x200E, 0x200F, 0xFEFF, 0xE0001, 0x2028...0x202E, 0x2060...0x206F, 0xFFF9...0xFFFB, 0xE0020...0xE007F: true
        default: scalar.properties.generalCategory == .control
        }
    }

    /// The three subdivision flags whose tag characters stay: a black flag (U+1F3F4), the tag letters of England (gbeng), Scotland (gbsct) or
    /// Wales (gbwls), and the cancel tag (U+E007F). Any other tag character is hidden: a general rule for tag sequences would let a text
    /// carry words after any base emoji.
    private static let keptFlags: [[UInt32]] = [
        [0x1F3F4, 0xE0067, 0xE0062, 0xE0065, 0xE006E, 0xE0067, 0xE007F],
        [0x1F3F4, 0xE0067, 0xE0062, 0xE0073, 0xE0063, 0xE0074, 0xE007F],
        [0x1F3F4, 0xE0067, 0xE0062, 0xE0077, 0xE006C, 0xE0073, 0xE007F],
    ]

    private struct Judged {
        let scalar: Unicode.Scalar
        let isHidden: Bool
    }

    /// Each character of `text` and whether it is hidden: `isHidden`, except in a kept flag, which is passed over whole.
    private static func judged(_ text: String) -> [Judged] {
        let scalars = Array(text.unicodeScalars)
        var found: [Judged] = []
        found.reserveCapacity(scalars.count)
        var at = 0
        while at < scalars.count {
            if let flag = keptFlags.first(where: { startsWith($0, in: scalars, at: at) }) {
                for scalar in scalars[at..<(at + flag.count)] { found.append(Judged(scalar: scalar, isHidden: false)) }
                at += flag.count
            } else {
                found.append(Judged(scalar: scalars[at], isHidden: isHidden(scalars[at])))
                at += 1
            }
        }
        return found
    }

    private static func startsWith(_ flag: [UInt32], in scalars: [Unicode.Scalar], at: Int) -> Bool {
        at + flag.count <= scalars.count && zip(flag, scalars[at...]).allSatisfy { $0 == $1.value }
    }

    /// `text` with each hidden character a `?`, except those `isKept` names (a tab and the line breaks of a text).
    private static func marked(_ text: String, isKept: (Unicode.Scalar) -> Bool) -> String {
        let all = judged(text)
        guard all.contains(where: { $0.isHidden && !isKept($0.scalar) }) else { return text }
        var scalars = String.UnicodeScalarView()
        for one in all { scalars.append(one.isHidden && !isKept(one.scalar) ? "?" : one.scalar) }
        return String(scalars)
    }
}

/// A label the node gives, read for showing: its hidden characters are `?` from the moment it is decoded, so that no screen can show
/// one by forgetting. Everything else reads as the node wrote it.
@propertyWrapper
public struct Shown: Decodable, Equatable, Sendable {
    private var text: String

    /// Set only from inside the type that holds it (`private(set)`), and shown the same way whatever sets it.
    public var wrappedValue: String {
        get { text }
        set { text = NodeLabel.shown(newValue) }
    }

    public init(wrappedValue: String) {
        text = NodeLabel.shown(wrappedValue)
    }

    public init(from decoder: any Decoder) throws {
        text = NodeLabel.shown(try decoder.singleValueContainer().decode(String.self))
    }
}

/// `Shown` for a field the app also sends back to the node or signs: it keeps what the node wrote (`$field`), because a display transform
/// must not change what is signed, or the signature covers bytes nobody sent. The raw value is for sending, never for drawing, and only
/// the fields that are sent back keep it.
@propertyWrapper
public struct ShownWithRaw: Decodable, Equatable, Sendable {
    private var raw: String
    private var text: String

    public var wrappedValue: String {
        get { text }
        set {
            raw = newValue
            text = NodeLabel.shown(newValue)
        }
    }

    public var projectedValue: String { raw }

    public init(wrappedValue: String) {
        raw = wrappedValue
        text = NodeLabel.shown(wrappedValue)
    }

    public init(from decoder: any Decoder) throws {
        raw = try decoder.singleValueContainer().decode(String.self)
        text = NodeLabel.shown(raw)
    }
}

/// The same for a label that may be missing: it is `nil` when the node leaves it out or says `null`, and shown otherwise.
@propertyWrapper
public struct ShownIfPresent: Decodable, Equatable, Sendable {
    private var text: String?

    public var wrappedValue: String? {
        get { text }
        set { text = newValue.map(NodeLabel.shown) }
    }

    public init(wrappedValue: String?) {
        text = wrappedValue.map(NodeLabel.shown)
    }

    public init(from decoder: any Decoder) throws {
        let container = try decoder.singleValueContainer()
        text = container.decodeNil() ? nil : NodeLabel.shown(try container.decode(String.self))
    }
}

/// `ShownIfPresent` for a field the app also matches against what the node wrote elsewhere (a work item's assignee is a participant's id): it keeps what the node wrote (`$field`),
/// for matching and never for drawing.
@propertyWrapper
public struct ShownWithRawIfPresent: Decodable, Equatable, Sendable {
    private var raw: String?
    private var text: String?

    public var wrappedValue: String? {
        get { text }
        set {
            raw = newValue
            text = newValue.map(NodeLabel.shown)
        }
    }

    public var projectedValue: String? { raw }

    public init(wrappedValue: String?) {
        raw = wrappedValue
        text = wrappedValue.map(NodeLabel.shown)
    }

    public init(from decoder: any Decoder) throws {
        let container = try decoder.singleValueContainer()
        raw = container.decodeNil() ? nil : try container.decode(String.self)
        text = raw.map(NodeLabel.shown)
    }
}

extension KeyedDecodingContainer {
    /// A label the node leaves out is `nil`, as an optional field is, though its wrapper is not optional.
    public func decode(_ type: ShownWithRawIfPresent.Type, forKey key: Key) throws -> ShownWithRawIfPresent {
        try decodeIfPresent(type, forKey: key) ?? ShownWithRawIfPresent(wrappedValue: nil)
    }
}

/// A list of labels the node gives (what a participant holds, the other epics a reading overlaps): each is shown, in the order the node gave.
@propertyWrapper
public struct ShownList: Decodable, Equatable, Sendable {
    private var values: [String]

    public var wrappedValue: [String] {
        get { values }
        set { values = newValue.map(NodeLabel.shown) }
    }

    public init(wrappedValue: [String]) {
        values = wrappedValue.map(NodeLabel.shown)
    }

    public init(from decoder: any Decoder) throws {
        values = try decoder.singleValueContainer().decode([String].self).map(NodeLabel.shown)
    }
}

/// The same for a map of labels by id that may be missing (whom each request is answered for): the values are shown, the keys (ids)
/// are as the node wrote them, and a missing map is `nil`.
@propertyWrapper
public struct ShownValuesIfPresent: Decodable, Equatable, Sendable {
    private var values: [String: String]?

    public var wrappedValue: [String: String]? {
        get { values }
        set { values = newValue.map { $0.mapValues(NodeLabel.shown) } }
    }

    public init(wrappedValue: [String: String]?) {
        values = wrappedValue.map { $0.mapValues(NodeLabel.shown) }
    }

    public init(from decoder: any Decoder) throws {
        let container = try decoder.singleValueContainer()
        values = container.decodeNil() ? nil : try container.decode([String: String].self).mapValues(NodeLabel.shown)
    }
}

extension KeyedDecodingContainer {
    /// A map the node leaves out is `nil`, as an optional field is, though its wrapper is not optional.
    public func decode(_ type: ShownValuesIfPresent.Type, forKey key: Key) throws -> ShownValuesIfPresent {
        try decodeIfPresent(type, forKey: key) ?? ShownValuesIfPresent(wrappedValue: nil)
    }
}

extension KeyedDecodingContainer {
    /// A label the node leaves out is `nil`, as an optional field is, though its wrapper is not optional.
    public func decode(_ type: ShownIfPresent.Type, forKey key: Key) throws -> ShownIfPresent {
        try decodeIfPresent(type, forKey: key) ?? ShownIfPresent(wrappedValue: nil)
    }
}

/// A text the node gives that is written in lines (a request's context and document, a message, a comment, what an agent says it does):
/// shown with the same hidden characters as `?`, and with its line breaks and tabs kept.
@propertyWrapper
public struct ShownText: Decodable, Equatable, Sendable {
    private var text: String

    public var wrappedValue: String {
        get { text }
        set { text = NodeLabel.shownText(newValue) }
    }

    public init(wrappedValue: String) {
        text = NodeLabel.shownText(wrappedValue)
    }

    public init(from decoder: any Decoder) throws {
        text = NodeLabel.shownText(try decoder.singleValueContainer().decode(String.self))
    }
}

/// `ShownText` for a field the app also sends back: it keeps what the node wrote (`$field`), for sending and never for drawing.
@propertyWrapper
public struct ShownTextWithRaw: Decodable, Equatable, Sendable {
    private var raw: String
    private var text: String

    public var wrappedValue: String {
        get { text }
        set {
            raw = newValue
            text = NodeLabel.shownText(newValue)
        }
    }

    public var projectedValue: String { raw }

    public init(wrappedValue: String) {
        raw = wrappedValue
        text = NodeLabel.shownText(wrappedValue)
    }

    public init(from decoder: any Decoder) throws {
        raw = try decoder.singleValueContainer().decode(String.self)
        text = NodeLabel.shownText(raw)
    }
}

/// The same for a text that may be missing.
@propertyWrapper
public struct ShownTextIfPresent: Decodable, Equatable, Sendable {
    private var text: String?

    public var wrappedValue: String? {
        get { text }
        set { text = newValue.map(NodeLabel.shownText) }
    }

    public init(wrappedValue: String?) {
        text = wrappedValue.map(NodeLabel.shownText)
    }

    public init(from decoder: any Decoder) throws {
        let container = try decoder.singleValueContainer()
        text = container.decodeNil() ? nil : NodeLabel.shownText(try container.decode(String.self))
    }
}

extension KeyedDecodingContainer {
    /// A text the node leaves out is `nil`, as an optional field is.
    public func decode(_ type: ShownTextIfPresent.Type, forKey key: Key) throws -> ShownTextIfPresent {
        try decodeIfPresent(type, forKey: key) ?? ShownTextIfPresent(wrappedValue: nil)
    }
}

