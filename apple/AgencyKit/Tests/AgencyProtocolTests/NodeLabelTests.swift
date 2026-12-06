@testable import AgencyProtocol
import Foundation
import Testing

@Suite("Labels from the node are shown without what can reorder them")
struct NodeLabelTests {
    private func scalar(_ value: UInt32) -> String { String(Unicode.Scalar(value)!) }

    @Test("the control characters, the bidirectional controls, the zero-width space, the word joiner and the byte order mark are shown as ?")
    func hidden() {
        var shown: [UInt32] = [0x00, 0x09, 0x0A, 0x0D, 0x1F, 0x7F, 0x80, 0x9F, 0x061C, 0x200B, 0x200E, 0x200F, 0x2060, 0xFEFF]
        shown += Array(0x202A...0x202E) + Array(0x2066...0x2069)
        for value in shown {
            #expect(NodeLabel.shown("a" + scalar(value) + "b") == "a?b", Comment(rawValue: "U+\(String(value, radix: 16, uppercase: true))"))
        }
    }

    @Test("a right-to-left override is shown, so that it cannot reorder what follows it")
    func override() {
        #expect(NodeLabel.shown("Erin\u{202E}) 代理で答える") == "Erin?) 代理で答える")
        #expect(NodeLabel.shown("\u{2066}x\u{2069}") == "?x?")
        #expect(NodeLabel.shown("zero\u{200B}width") == "zero?width")
        #expect(NodeLabel.shown("line\u{2028}one\u{2029}two") == "line?one?two")
        #expect(NodeLabel.shown("pay\u{00AD}roll") == "pay?roll")
    }

    @Test("what is part of how a script or an emoji is written stays: the joiner and non-joiner, tag characters, text in any script")
    func kept() {
        let family = "👨\u{200D}👩\u{200D}👧"
        let flag = "🏴\u{E0067}\u{E0062}\u{E0065}\u{E006E}\u{E0067}\u{E007F}"
        let persian = "می\u{200C}خواهم"
        for text in [family, flag, persian, "Acme", "営業部 (Sales)", "O’Brien — “quoted”", "a b", "\u{00A0}", "é", "\u{0600}12"] {
            #expect(NodeLabel.shown(text) == text, Comment(rawValue: text))
        }
    }

    @Test("a label with none of them is returned as it is, and every one of several is replaced")
    func several() {
        #expect(NodeLabel.shown("") == "")
        #expect(NodeLabel.shown("\u{202E}\u{200B}\n") == "???")
        #expect(NodeLabel.isHidden("\u{202E}") && !NodeLabel.isHidden("\u{200D}") && !NodeLabel.isHidden("a"))
    }

    @Test("the property wrapper shows a decoded label and one that is set, and decodes everything else as it was written")
    func wrapper() throws {
        struct Named: Decodable, Equatable {
            @Shown var label: String
            let id: String
        }
        let named = try JSONDecoder().decode(Named.self, from: Data(#"{"id":"a\u202Eb","label":"Erin\u202E (x)\u200B"}"#.utf8))
        #expect(named.label == "Erin? (x)?", "the label is shown")
        #expect(named.id == "a\u{202E}b", "only what is a label is changed")
        var set = Shown(wrappedValue: "x\u{FEFF}y")
        #expect(set.wrappedValue == "x?y")
        set.wrappedValue = "\u{202D}"
        #expect(set.wrappedValue == "?")
    }

    @Test("the tag characters are hidden but in the three flags of the shared file, which are shown whole, and not with one more or less")
    func tagCharacters() throws {
        let shared = try SharedSet()
        #expect(shared.keptSequences.count == 3)
        let tag = "\u{E0041}"
        for flag in shared.keptSequences.map({ $0.map { String(Unicode.Scalar(UInt32($0, radix: 16)!)!) }.joined() }) {
            #expect(NodeLabel.shown(flag) == flag && NodeLabel.shownText(flag) == flag && !NodeLabel.hasHidden(flag), Comment(rawValue: flag))
            #expect(NodeLabel.shown("a" + flag + "b") == "a" + flag + "b")
            #expect(NodeLabel.shown(flag + tag) == flag + "?")
            #expect(NodeLabel.shown(tag + flag) == "?" + flag)
            #expect(NodeLabel.hasHidden(flag + tag) && NodeLabel.hidden(in: tag + flag + tag).count == 2)
            for drop in 1..<flag.unicodeScalars.count {
                var scalars = Array(flag.unicodeScalars)
                scalars.remove(at: drop)
                #expect(NodeLabel.hasHidden(String(String.UnicodeScalarView(scalars))), Comment(rawValue: "dropped \(drop)"))
            }
        }
        #expect(NodeLabel.hidden(in: "a\u{202E}\u{E0041}b\u{200B}") == ["\u{202E}", "\u{E0041}", "\u{200B}"])
    }

    // MARK: The shared file

    /// `testdata/label-hidden-chars.json`: the set as the node's `is_hidden_char` has it, which the web client's test and a Rust test of the
    /// node read too, so that the three cannot drift.
    private struct SharedSet: Decodable {
        struct Case: Decodable { let text: String; let printable: String }
        let mark: String
        let hidden: [[String]]
        /// The only sequences in which tag characters stay, each as hex code points.
        let keptSequences: [[String]]
        /// The code points of `hidden` that a text keeps, because it is written in lines.
        let textKeeps: [String]
        let cases: [Case]
        let textCases: [Case]

        init(from file: String = #filePath) throws {
            var url = URL(fileURLWithPath: file)
            for _ in 0..<5 { url.deleteLastPathComponent() }
            self = try JSONDecoder().decode(SharedSet.self, from: Data(contentsOf: url.appendingPathComponent("testdata/label-hidden-chars.json")))
        }

        /// The ranges of `hidden` and the code points of `textKeeps` as numbers, read once: the tests ask about every code point, and reading the hex text of each range for
        /// each of them is most of the time they take.
        struct Numbers {
            let ranges: [ClosedRange<UInt32>]
            let textKeeps: Set<UInt32>
        }

        func numbers() throws -> Numbers {
            func number(_ hex: String) throws -> UInt32 {
                guard let value = UInt32(hex, radix: 16) else { throw CocoaError(.fileReadCorruptFile) }
                return value
            }
            return try Numbers(ranges: hidden.map { try number($0[0])...number($0[1]) }, textKeeps: Set(textKeeps.map(number)))
        }
    }

    private static let allScalars: [Unicode.Scalar] = (UInt32(0)...0x10FFFF).compactMap { Unicode.Scalar($0) }

    /// The code points, in U+ form, at which `isHidden` does not say what the shared file says; empty when it does for every one.
    private static func disagreements(_ isHidden: (Unicode.Scalar) -> Bool, expected: (UInt32) -> Bool) -> [String] {
        allScalars.filter { isHidden($0) != expected($0.value) }.map { "U+" + String($0.value, radix: 16, uppercase: true) }
    }

    @Test("every code point is hidden exactly when the shared file says it is, so that the set cannot drift from the node's and the web's")
    func theSharedSet() throws {
        let shared = try SharedSet()
        #expect(shared.mark == "?" && shared.hidden.count >= 9)
        let numbers = try shared.numbers()
        let wrong = Self.disagreements(NodeLabel.isHidden) { value in numbers.ranges.contains { $0.contains(value) } }
        #expect(wrong.isEmpty, Comment(rawValue: wrong.prefix(8).joined(separator: ", ") + " (\(wrong.count))"))
    }

    @Test("a text hides exactly what the shared file's `hidden` lists except what its `textKeeps` names, for every code point, and its text cases come out as the file says")
    func theTextSet() throws {
        let shared = try SharedSet()
        #expect(Set(shared.textKeeps) == ["0009", "000A", "000D"] && shared.textCases.count >= 8)
        let numbers = try shared.numbers()
        let wrong = Self.disagreements(NodeLabel.isHiddenInText) { value in numbers.ranges.contains { $0.contains(value) } && !numbers.textKeeps.contains(value) }
        #expect(wrong.isEmpty, Comment(rawValue: wrong.prefix(8).joined(separator: ", ") + " (\(wrong.count))"))
        for one in shared.textCases { #expect(NodeLabel.shownText(one.text) == one.printable, Comment(rawValue: one.text)) }
    }

    @Test("the comparison against the shared file names each code point on which the two disagree, in both directions, and none when they agree")
    func comparison() {
        #expect(Self.disagreements({ $0.value == 0x41 }, expected: { $0 == 0x42 }) == ["U+41", "U+42"])
        #expect(Self.disagreements({ $0.value == 0x41 }, expected: { $0 == 0x41 }).isEmpty)
        #expect(Self.disagreements({ _ in true }, expected: { _ in false }).count == Self.allScalars.count)
        #expect(Self.allScalars.count == 0x110000 - 0x800, "every code point but the surrogates")
    }

    @Test("the text wrappers show a decoded text and a set one, and keep a missing one missing")
    func textWrappers() throws {
        struct Paragraph: Decodable, Equatable {
            @ShownText var body: String
            @ShownTextIfPresent var more: String?
        }
        let both = try JSONDecoder().decode(Paragraph.self, from: Data(#"{"body":"a\u202E\nb","more":"c\u200B\nd"}"#.utf8))
        #expect(both.body == "a?\nb" && both.more == "c?\nd")
        let none = try JSONDecoder().decode(Paragraph.self, from: Data(#"{"body":"x"}"#.utf8))
        #expect(none.more == nil)
        let null = try JSONDecoder().decode(Paragraph.self, from: Data(#"{"body":"x","more":null}"#.utf8))
        #expect(null.more == nil)
        var text = ShownText(wrappedValue: "x\u{FEFF}\ny")
        #expect(text.wrappedValue == "x?\ny")
        text.wrappedValue = "\u{202D}\n"
        #expect(text.wrappedValue == "?\n")
    }

    @Test("every case of the shared file is shown as the file says, the ends of each range and the characters next to them included")
    func theSharedCases() throws {
        let shared = try SharedSet()
        #expect(shared.cases.count >= 40)
        for one in shared.cases { #expect(NodeLabel.shown(one.text) == one.printable, Comment(rawValue: one.text)) }
    }
}
