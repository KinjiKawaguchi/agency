import Foundation

/// How one shape of an icon is drawn, as the sheet says it.
public struct IconPart: Equatable, Sendable {
    public enum Shape: Equatable, Sendable {
        case path([PathSegment])
        case circle(cx: Double, cy: Double, r: Double)
        case rect(x: Double, y: Double, width: Double, height: Double, cornerRadius: Double)
    }

    public let shape: Shape
    /// The share of the current colour the shape is filled with; `nil` is no fill.
    public let fillOpacity: Double?
    public let strokes: Bool
    public let lineWidth: Double
    /// Whether the ends and the joins of the line are round (the icons') or plain (the SVG default, which the state marks use).
    public let hasRoundEnds: Bool
    /// The lengths of the dashes and the gaps of a dashed line; empty is a solid one.
    public let dash: [Double]
}

/// One symbol of the sheet: the word that names it (`<title>`), what it means (`<desc>`), and its shapes on a 24 by 24 grid.
public struct IconDrawing: Equatable, Sendable {
    public static let grid = 24.0

    public let title: String
    public let meaning: String
    public let parts: [IconPart]
}

/// The owner's icon sheet (`design/icons/icons.svg`, kept as it is in `IconSheetSource`): 24 by 24 grid, line 1.5, round ends and joins, the current colour, one soft fill on
/// the main shape. Read here once, with the few elements the sheet uses (`symbol`, `title`, `desc`, `circle`, `rect`, `path`), and drawn by the UI from that data.
public enum IconSheet {
    public static let all: [String: IconDrawing] = parse(IconSheetSource.svg)

    /// The `fill-opacity` the sheet gives the soft fill of an icon's main shape, as the sheet writes it: the UI tells that fill from a solid one by it.
    public static let softFill = 0.13

    public static func drawing(_ name: IconName) -> IconDrawing? { all[name.symbolID] }
    public static func drawing(_ name: StateMarkName) -> IconDrawing? { all[name.symbolID] }

    /// The symbols of an SVG by id.
    public static func parse(_ svg: String) -> [String: IconDrawing] {
        var result: [String: IconDrawing] = [:]
        for symbol in matches(of: #"<symbol\b([^>]*)>(.*?)</symbol>"#, in: svg) {
            let own = attributes(of: symbol[0])
            guard let id = own["id"] else { continue }
            let body = symbol[1]
            let defaults = Defaults(
                fill: own["fill"], stroke: own["stroke"], strokeWidth: own["stroke-width"].flatMap(Double.init), lineCap: own["stroke-linecap"], lineJoin: own["stroke-linejoin"]
            )
            let title = matches(of: #"<title>(.*?)</title>"#, in: body).first?[0] ?? ""
            let meaning = matches(of: #"<desc>(.*?)</desc>"#, in: body).first?[0] ?? ""
            let parts = matches(of: #"<(circle|rect|path)\b([^>]*?)/?>"#, in: body).compactMap { part($0[0], attributes(of: $0[1]), defaults) }
            result[id] = IconDrawing(title: title, meaning: meaning, parts: parts)
        }
        return result
    }

    private struct Defaults {
        let fill: String?
        let stroke: String?
        let strokeWidth: Double?
        let lineCap: String?
        let lineJoin: String?
    }

    private static func part(_ tag: String, _ a: [String: String], _ defaults: Defaults) -> IconPart? {
        func number(_ key: String) -> Double { a[key].flatMap(Double.init) ?? 0 }
        let shape: IconPart.Shape
        switch tag {
        case "circle": shape = .circle(cx: number("cx"), cy: number("cy"), r: number("r"))
        case "rect": shape = .rect(x: number("x"), y: number("y"), width: number("width"), height: number("height"), cornerRadius: number("rx"))
        case "path": shape = .path(SVGPath.segments(a["d"] ?? ""))
        default: return nil
        }
        // A shape without a fill says the symbol's; the SVG default fill is solid, and the default stroke is none.
        let fill = a["fill"] ?? defaults.fill ?? "currentColor"
        let stroke = a["stroke"] ?? defaults.stroke ?? "none"
        let dash = (a["stroke-dasharray"] ?? "").split(whereSeparator: { $0 == " " || $0 == "," }).compactMap { Double($0) }
        return IconPart(
            shape: shape, fillOpacity: fill == "none" ? nil : (a["fill-opacity"].flatMap(Double.init) ?? 1), strokes: stroke != "none",
            lineWidth: a["stroke-width"].flatMap(Double.init) ?? defaults.strokeWidth ?? 1,
            hasRoundEnds: (a["stroke-linecap"] ?? defaults.lineCap) == "round" && (a["stroke-linejoin"] ?? defaults.lineJoin) == "round", dash: dash
        )
    }

    private static func attributes(of text: String) -> [String: String] {
        var out: [String: String] = [:]
        for pair in matches(of: #"([A-Za-z][A-Za-z0-9-]*)="([^"]*)""#, in: text) { out[pair[0]] = pair[1] }
        return out
    }

    /// The capture groups of every match of a pattern, the pattern matching across lines.
    private static func matches(of pattern: String, in text: String) -> [[String]] {
        guard let expression = try? NSRegularExpression(pattern: pattern, options: [.dotMatchesLineSeparators]) else { return [] }
        let whole = NSRange(text.startIndex..., in: text)
        return expression.matches(in: text, range: whole).map { match in
            (1..<match.numberOfRanges).map { index in
                Range(match.range(at: index), in: text).map { String(text[$0]) } ?? ""
            }
        }
    }
}
