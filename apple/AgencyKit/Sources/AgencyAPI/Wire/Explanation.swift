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
        /// A non-negative integer: the number is it divided by 10 to the power of the bars' `decimals`.
        public let value: Int
    }

    public struct CheckItem: Decodable, Equatable, Sendable {
        @Shown public private(set) var text: String
        public let done: Bool
    }

    public enum Part: Equatable, Sendable {
        case text(title: String?, text: String)
        case delta(title: String?, rows: [DeltaRow])
        /// `recommended` is the index of the column the author recommends, counting the first column of names.
        case table(title: String?, columns: [String], rows: [[String]], recommended: Int?)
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

    private enum Keys: String, CodingKey { case summary, background, parts }

    /// A mock that may not be drawn as a page (a third, or a page that is empty or too long) stands as its fallback in a text part of the same title.
    static func limited(_ parts: [Part]) -> [Part] {
        var mocks = 0
        return parts.map { part in
            guard case .mock(let title, let html, let fallback) = part else { return part }
            mocks += 1
            let isDrawable = mocks <= maxMocks && !html.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty && html.count <= maxMockPage
            return isDrawable ? part : .text(title: title, text: fallback)
        }
    }

    public init(from decoder: any Decoder) throws {
        let container = try decoder.container(keyedBy: Keys.self)
        _summary = try container.decode(Shown.self, forKey: .summary)
        background = try container.decode(Background.self, forKey: .background)
        // A part of a type that is not known is left out; a part of a known type that does not parse makes the whole explanation not parse.
        parts = Self.limited(try container.decode([PartSlot].self, forKey: .parts).compactMap(\.part))
    }
}

/// One part of the wire: a part this release knows, or `nil` for a type it does not.
private struct PartSlot: Decodable {
    let part: Explanation.Part?

    private enum Keys: String, CodingKey { case type, title, text, rows, columns, recommended, items, decimals, max, unit, html, fallback }

    init(from decoder: any Decoder) throws {
        let container = try decoder.container(keyedBy: Keys.self)
        let type = try container.decode(String.self, forKey: .type)
        let title = try container.decodeIfPresent(Shown.self, forKey: .title)?.wrappedValue
        switch type {
        case "text": part = .text(title: title, text: try container.decode(ShownText.self, forKey: .text).wrappedValue)
        case "delta": part = .delta(title: title, rows: try container.decode([Explanation.DeltaRow].self, forKey: .rows))
        case "table":
            let columns = try container.decode([Shown].self, forKey: .columns).map(\.wrappedValue)
            let rows = try container.decode([[Shown]].self, forKey: .rows).map { $0.map(\.wrappedValue) }
            part = .table(title: title, columns: columns, rows: rows, recommended: try container.decodeIfPresent(Int.self, forKey: .recommended))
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
