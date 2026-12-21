import AgencyAPI
import Foundation

/// The numbers and the arrangement of an explanation, which the screen only draws.
public enum ExplanationFigures {
    /// The number of a bar: its integer divided by 10 to the power of `decimals`, written with that many decimals (612 with 1 decimal is `61.2`, 5 with 2 is `0.05`). Integer
    /// arithmetic, so that no float is ever shown. The protocol allows no negative value and the wire type refuses one, but the figure is written for any `Int` (`-5` with 2
    /// decimals is `-0.05`, and the smallest `Int` has a magnitude of its own).
    public static func number(value: Int, decimals: Int) -> String {
        let places = max(0, min(decimals, 3))
        let sign = value < 0 ? "-" : ""
        let magnitude = value.magnitude
        guard places > 0 else { return sign + String(magnitude) }
        var scale: UInt = 1
        for _ in 0..<places { scale *= 10 }
        // The fraction has at most `places` digits; behind a row of `places` zeros, its last `places` characters are the fraction with the zeros it needs in front.
        let fraction = String((String(repeating: "0", count: places) + String(magnitude % scale)).suffix(places))
        return "\(sign)\(magnitude / scale)." + fraction
    }

    /// What stands beside a bar: its number, and the unit when the author gave one (`61.2%`).
    public static func label(value: Int, decimals: Int, unit: String?) -> String {
        number(value: value, decimals: decimals) + (unit.map { $0 } ?? "")
    }

    /// How much of its track a bar fills, from 0 to 1: its value over the value that fills a bar (`max`, or the largest item when the author gave none). A value above it is
    /// a full bar, and nothing fills when there is nothing to scale to.
    public static func fill(value: Int, max: Int?, items: [Explanation.BarItem]) -> Double {
        let full = max ?? items.map(\.value).max() ?? 0
        // A value below nothing and a maximum of nothing are not bars the protocol allows, and nothing divides by them or draws below zero.
        guard full > 0, value > 0 else { return 0 }
        return min(1, Double(value) / Double(full))
    }

    /// Whether a part is small enough to stand beside another in a wide layout: a change of numbers, bars or a checklist. A text, a table, a caution and a source take the
    /// whole width.
    public static func isSmall(_ part: Explanation.Part) -> Bool {
        switch part {
        case .delta, .bars, .checklist: true
        case .text, .table, .caution, .source, .mock: false
        }
    }

    /// The parts in rows: one to a row, or, with `columns` of 2, two small parts side by side when two follow each other (a small part with no small neighbour has its row).
    public static func rows(_ parts: [Explanation.Part], columns: Int) -> [[Explanation.Part]] {
        guard columns >= 2 else { return parts.map { [$0] } }
        var rows: [[Explanation.Part]] = []
        var index = 0
        while index < parts.count {
            if isSmall(parts[index]), index + 1 < parts.count, isSmall(parts[index + 1]) {
                rows.append([parts[index], parts[index + 1]])
                index += 2
            } else {
                rows.append([parts[index]])
                index += 1
            }
        }
        return rows
    }
}
