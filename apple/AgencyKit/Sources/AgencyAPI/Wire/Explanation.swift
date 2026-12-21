import AgencyProtocol
import Foundation

/// What a reader who knows nothing of the team needs to decide, written by the one who asks, as plain data the app draws itself (`docs/protocol.md`,
/// "Rich requests"; the capability `richRequests`): a summary, the background, and parts from a closed catalog. Every text is the author's, shown with its hidden
/// characters replaced, and never read as Markdown or HTML (a web address in a free text is a link where it is drawn, `AuthoredText`).
public struct Explanation: Decodable, Equatable, Sendable {
    /// One sentence: what is to be decided (no line break: it is shown as `?`).
    @Shown public private(set) var summary: String
    public let background: Background
    /// The parts in order. A part of a type this release does not know is left out, and the rest stays.
    public let parts: [Part]
    /// The request's main body as a page (capability `requestPages`), or none: a page that does not read or is beyond its limits is left out, and the request stays.
    public let page: Page?

    public struct Background: Decodable, Equatable, Sendable {
        @ShownText public private(set) var about: String
        @ShownText public private(set) var whyNow: String
        @ShownText public private(set) var ifNobodyDecides: String
        public let terms: [Term]

        /// What is left to draw: what is empty is left out with its heading.
        public var isEmpty: Bool { about.isEmpty && whyNow.isEmpty && ifNobodyDecides.isEmpty && terms.isEmpty }

        private enum Keys: String, CodingKey { case about, whyNow, ifNobodyDecides, terms }

        /// The three texts are required and may be empty; the terms are an optional member (`terms?` in `docs/protocol.md`), and none is an empty list.
        public init(from decoder: any Decoder) throws {
            let container = try decoder.container(keyedBy: Keys.self)
            _about = try container.decode(ShownText.self, forKey: .about)
            _whyNow = try container.decode(ShownText.self, forKey: .whyNow)
            _ifNobodyDecides = try container.decode(ShownText.self, forKey: .ifNobodyDecides)
            terms = try container.decodeIfPresent([Term].self, forKey: .terms) ?? []
        }
    }

    public struct Term: Decodable, Equatable, Sendable {
        @Shown public private(set) var term: String
        /// One line: a line break in it is a hidden character and is shown as `?`, since the protocol allows a newline only in a text, a caution and the background's three texts.
        @Shown public private(set) var meaning: String
    }

    public enum Effect: String, Sendable { case better, worse }

    public struct DeltaRow: Decodable, Equatable, Sendable {
        @Shown public private(set) var label: String
        @Shown public private(set) var from: String
        @Shown public private(set) var to: String
        /// The author's claim that the change is good or bad; a word this release does not know is read as absent.
        public let effect: Effect?

        private enum Keys: String, CodingKey { case label, from, to, effect }

        public init(from decoder: any Decoder) throws {
            let container = try decoder.container(keyedBy: Keys.self)
            _label = try container.decode(Shown.self, forKey: .label)
            _from = try container.decode(Shown.self, forKey: .from)
            _to = try container.decode(Shown.self, forKey: .to)
            effect = (try? container.decodeIfPresent(String.self, forKey: .effect)).flatMap { $0 }.flatMap(Effect.init(rawValue:))
        }
    }

    public struct BarItem: Decodable, Equatable, Sendable {
        @Shown public private(set) var label: String
        /// A non-negative integer: the number is it divided by 10 to the power of the bars' `decimals`. A negative one refuses the explanation, as a negative number refuses an evaluation
        /// (`KeyedDecodingContainer.amount`): the request stays and has no explanation.
        public let value: Int

        private enum Keys: String, CodingKey { case label, value }

        public init(from decoder: any Decoder) throws {
            let container = try decoder.container(keyedBy: Keys.self)
            _label = try container.decode(Shown.self, forKey: .label)
            let value = try container.decode(Int.self, forKey: .value)
            guard value >= 0 else { throw DecodingError.dataCorruptedError(forKey: .value, in: container, debugDescription: "not a non-negative integer") }
            self.value = value
        }
    }

    public struct CheckItem: Decodable, Equatable, Sendable {
        @Shown public private(set) var text: String
        public let done: Bool
    }

    /// How the node says a text or a cell stands: a word it checked (`good` for what is kept or well, `warn` for what needs the owner's eye), never a colour or a plugin's own text. A word
    /// this release does not know is no tone.
    public enum Tone: String, Sendable {
        case good, warn
    }

    /// The tone of one cell of a table: `row` counts the rows given from 0, `column` the columns from 0 (the first included); the header is never toned.
    public struct CellTone: Equatable, Sendable {
        public let row: Int
        public let column: Int
        public let tone: Tone

        public init(row: Int, column: Int, tone: Tone) {
            self.row = row
            self.column = column
            self.tone = tone
        }
    }

    public enum Part: Equatable, Sendable {
        case text(title: String?, text: String, tone: Tone?)
        case delta(title: String?, rows: [DeltaRow])
        /// `recommended` is the index of the column the author recommends, counting the first column of names.
        /// `tones` name cells of the rows, each at most once.
        case table(title: String?, columns: [String], rows: [[String]], recommended: Int?, tones: [CellTone])
        /// `max` is the value that fills a bar, in the unit of `value`; none scales to the largest item.
        case bars(title: String?, items: [BarItem], decimals: Int, max: Int?, unit: String?)
        case checklist(title: String?, items: [CheckItem])
        case caution(text: String)
        case source(text: String)
        /// A design's page the author made, and what it shows in words. `html` is a whole static page, drawn only in the sandbox of "Mocks" (`docs/protocol.md`); `fallback` is
        /// what stands in its place wherever the page is not drawn, and what a screen reader says of it.
        case mock(title: String, html: String, fallback: String)
    }

    /// How many mocks an explanation may carry, and the most characters a page may have (`docs/protocol.md`, "Rich requests"). The node keeps to both; a mock beyond them that
    /// reaches the app is drawn as its fallback, never as a page.
    public static let maxMocks = 2
    public static let maxMockPage = 60_000

    private enum Keys: String, CodingKey { case summary, background, parts, page }

    /// A mock that may not be drawn as a page (a third, or a page that is empty or too long) stands as its fallback in a text part of the same title.
    static func limited(_ parts: [Part]) -> [Part] {
        var mocks = 0
        return parts.map { part in
            guard case .mock(let title, let html, let fallback) = part else { return part }
            mocks += 1
            let isDrawable = mocks <= maxMocks && !html.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty && html.count <= maxMockPage
            return isDrawable ? part : .text(title: title, text: fallback, tone: nil)
        }
    }

    public init(from decoder: any Decoder) throws {
        let container = try decoder.container(keyedBy: Keys.self)
        _summary = try container.decode(Shown.self, forKey: .summary)
        background = try container.decode(Background.self, forKey: .background)
        // A part of a type that is not known is left out; a part of a known type that does not parse makes the whole explanation not parse.
        parts = Self.limited(try container.decode([PartSlot].self, forKey: .parts).compactMap(\.part))
        // A page that does not read, or is beyond its limits, is none: the request and the rest of the explanation stay.
        page = try? container.decodeIfPresent(Page.self, forKey: .page)
    }
}

/// One part of the wire: a part this release knows, or `nil` for a type it does not.
struct PartSlot: Decodable {
    let part: Explanation.Part?

    private enum Keys: String, CodingKey { case type, title, text, rows, columns, recommended, items, decimals, max, unit, html, fallback, tone, tones }

    init(from decoder: any Decoder) throws {
        let container = try decoder.container(keyedBy: Keys.self)
        let type = try container.decode(String.self, forKey: .type)
        let title = try container.decodeIfPresent(Shown.self, forKey: .title)?.wrappedValue
        switch type {
        case "text": part = .text(title: title, text: try container.decode(ShownText.self, forKey: .text).wrappedValue, tone: Self.tone(in: container, forKey: .tone))
        case "delta": part = .delta(title: title, rows: try container.decode([Explanation.DeltaRow].self, forKey: .rows))
        case "table":
            let columns = try container.decode([Shown].self, forKey: .columns).map(\.wrappedValue)
            let rows = try container.decode([[Shown]].self, forKey: .rows).map { $0.map(\.wrappedValue) }
            part = .table(title: title, columns: columns, rows: rows, recommended: try container.decodeIfPresent(Int.self, forKey: .recommended), tones: Self.cellTones(in: container))
        case "bars":
            part = .bars(
                title: title, items: try container.decode([Explanation.BarItem].self, forKey: .items), decimals: try container.decodeIfPresent(Int.self, forKey: .decimals) ?? 0,
                max: try container.decodeIfPresent(Int.self, forKey: .max), unit: try container.decodeIfPresent(Shown.self, forKey: .unit)?.wrappedValue
            )
        case "checklist": part = .checklist(title: title, items: try container.decode([Explanation.CheckItem].self, forKey: .items))
        case "caution": part = .caution(text: try container.decode(ShownText.self, forKey: .text).wrappedValue)
        case "source": part = .source(text: try container.decode(Shown.self, forKey: .text).wrappedValue)
        case "mock":
            // The page is the author's as it is written: its newlines and tabs are the page's, and nothing here changes a character of it. The title is one line and the fallback may have lines.
            part = .mock(
                title: try container.decode(Shown.self, forKey: .title).wrappedValue, html: try container.decode(String.self, forKey: .html),
                fallback: try container.decode(ShownText.self, forKey: .fallback).wrappedValue
            )
        default: part = nil
        }
    }

    /// A tone of this release, or none: a word it does not know, or one that is not a word, never stops the part from being read.
    private static func tone(in container: KeyedDecodingContainer<Keys>, forKey key: Keys) -> Explanation.Tone? {
        (try? container.decode(String.self, forKey: key)).flatMap(Explanation.Tone.init(rawValue:))
    }

    /// The tones of the cells, each cell once (the first says it), and none for an entry that does not read.
    private static func cellTones(in container: KeyedDecodingContainer<Keys>) -> [Explanation.CellTone] {
        let slots = (try? container.decode([ToneSlot].self, forKey: .tones)) ?? [] /* stand-in-ok(optional): a table with no tones is drawn untoned */
        var seen = Set<[Int]>()
        return slots.compactMap(\.cell).filter { seen.insert([$0.row, $0.column]).inserted }
    }
}

/// One entry of a table's `tones`: `nil` when it does not read, so that it does not take the others with it.
private struct ToneSlot: Decodable {
    let cell: Explanation.CellTone?

    private enum Keys: String, CodingKey { case row, column, tone }

    init(from decoder: any Decoder) throws {
        let container = try? decoder.container(keyedBy: Keys.self)
        guard let container, let row = try? container.decode(Int.self, forKey: .row), let column = try? container.decode(Int.self, forKey: .column),
              let tone = (try? container.decode(String.self, forKey: .tone)).flatMap(Explanation.Tone.init(rawValue:)) else { cell = nil; return }
        cell = Explanation.CellTone(row: row, column: column, tone: tone)
    }
}

/// An explanation that is not there, or does not parse, is `nil`: the request and the team's view stay, and `context` says what it says.
@propertyWrapper
public struct LenientExplanation: Decodable, Equatable, Sendable {
    public var wrappedValue: Explanation?

    public init(wrappedValue: Explanation?) { self.wrappedValue = wrappedValue }

    public init(from decoder: any Decoder) throws {
        wrappedValue = try? decoder.singleValueContainer().decode(Explanation.self)
    }
}

extension KeyedDecodingContainer {
    /// An explanation the node leaves out is `nil`, as an optional field is, though its wrapper is not optional.
    public func decode(_ type: LenientExplanation.Type, forKey key: Key) throws -> LenientExplanation {
        (try? decodeIfPresent(type, forKey: key)) ?? LenientExplanation(wrappedValue: nil)
    }
}
