import Foundation

/// What the owner types for a rule's limit, and the `TargetValue` the node takes for it (docs/protocol.md, "A unit's targets": one decimal text, 1 to 15 integer digits with no leading zero, an
/// optional point and 1 to 6 digits of which the last is not `0`). The owner types a figure in the rule's unit; a duration (a rule of `seconds`) is typed in the unit chosen beside it and
/// is sent in seconds, worked out exactly in whole units of a millionth, never as a floating-point number.
public enum LimitEntry {
    /// The unit a duration is typed in.
    public enum Unit: CaseIterable, Equatable, Sendable {
        case second, minute, hour, day

        /// How many seconds one of it is.
        var seconds: Int64 {
            switch self {
            case .second: 1
            case .minute: 60
            case .hour: 3_600
            case .day: 86_400
            }
        }
    }

    /// Why a figure is not taken: it is not a number, it has a fraction where only a whole number is meant, or it is more than the node takes.
    public enum Problem: Error, Equatable, Sendable {
        case notANumber, notWhole, outOfRange
    }

    private static let maxIntegerDigits = 15
    private static let maxFractionDigits = 6
    /// A duration typed in a unit is multiplied by up to 86,400 in whole millionths: more than 7 integer digits would not fit 64 bits, and is more days than anyone sets a limit of.
    private static let maxDurationDigits = 7
    private static let millionth: Int64 = 1_000_000

    /// The limit text for what was typed: `nil` for nothing typed (the rule has no limit of the owner's), else the text in the rule's unit, or why it is not taken. `unit` is the rule's
    /// (`count`, `percent`, `seconds`, `ratio`); `duration` is the unit a duration was typed in and is read only for `seconds`.
    public static func limit(from entry: String, unit: String, duration: Unit) -> Result<String?, Problem> {
        let typed = normalized(entry)
        guard !typed.isEmpty else { return .success(nil) }
        guard let (integer, fraction) = parts(of: typed) else { return .failure(.notANumber) }
        if unit == "count", !fraction.isEmpty { return .failure(.notWhole) }
        if unit == "seconds" { return seconds(integer: integer, fraction: fraction, duration: duration) }
        guard integer.count <= maxIntegerDigits, fraction.count <= maxFractionDigits else { return .failure(.outOfRange) }
        return .success(text(integer: integer, fraction: fraction))
    }

    /// What to show in the field for a limit the node holds, and the unit to show a duration in: a figure as the node wrote it, and for a duration the largest unit that holds it whole
    /// (days, then hours, then minutes), else seconds, so that what is shown is exactly the limit and saving it again changes nothing.
    public static func entry(of limit: String, unit: String) -> (text: String, duration: Unit) {
        guard unit == "seconds" else { return (limit, .second) }
        guard let (integer, fraction) = parts(of: limit), let total = scaled(integer: integer, fraction: fraction) else { return (limit, .second) }
        for candidate in [Unit.day, .hour, .minute] where total >= candidate.seconds * millionth && total % (candidate.seconds * millionth) == 0 {
            return (String(total / (candidate.seconds * millionth)), candidate)
        }
        return (limit, .second)
    }

    // MARK: Reading what was typed

    /// What was typed, with the spaces around it taken off and the full-width digits and point a Japanese keyboard types as the plain ones.
    private static func normalized(_ typed: String) -> String {
        let mapped = typed.map { plain[$0] ?? $0 }
        return String(mapped).trimmingCharacters(in: .whitespacesAndNewlines)
    }

    /// The digits 0 to 9 and the point as a Japanese keyboard types them, and the plain ones they stand for.
    private static let plain: [Character: Character] = Dictionary(uniqueKeysWithValues: zip("０１２３４５６７８９．", "0123456789."))

    /// The digits before and after the point of a text that is digits, or digits, a point and digits; `nil` for anything else (a sign, an exponent, a comma, a point with no digit beside it).
    private static func parts(of text: String) -> (integer: String, fraction: String)? {
        let pieces = text.split(separator: ".", omittingEmptySubsequences: false).map(String.init)
        guard pieces.count <= 2, let integer = pieces.first, !integer.isEmpty, integer.allSatisfy(isDigit) else { return nil }
        let fraction = pieces.dropFirst().first ?? ""
        guard pieces.count == 1 || (!fraction.isEmpty && fraction.allSatisfy(isDigit)) else { return nil }
        return (integer, fraction)
    }

    /// A plain ASCII digit and nothing else: a digit of another script, or a digit with a mark on it, is not one.
    private static func isDigit(_ character: Character) -> Bool {
        character.asciiValue.map { (48...57).contains($0) } ?? false
    }

    /// The node's one form of the digits: no leading zero (`0` itself is allowed), and no `0` at the end of the fraction, which then has no point at all when it is empty.
    private static func text(integer: String, fraction: String) -> String {
        let whole = String(integer.drop { $0 == "0" })
        let digits = whole.isEmpty ? "0" : whole
        let tail = String(fraction.reversed().drop { $0 == "0" }.reversed())
        return tail.isEmpty ? digits : "\(digits).\(tail)"
    }

    // MARK: Durations

    /// The figure in millionths of a unit as a whole number, or `nil` when it has more fraction digits than a millionth or more digits than 64 bits hold.
    private static func scaled(integer: String, fraction: String) -> Int64? {
        guard fraction.count <= maxFractionDigits, integer.count <= maxDurationDigits else { return nil }
        let padded = String((fraction + "000000").prefix(maxFractionDigits))
        guard let whole = Int64(integer), let part = Int64(padded) else { return nil }
        return whole * millionth + part
    }

    private static func seconds(integer: String, fraction: String, duration: Unit) -> Result<String?, Problem> {
        guard let typed = scaled(integer: integer, fraction: fraction) else { return .failure(.outOfRange) }
        let total = typed * duration.seconds
        let (whole, part) = (total / millionth, total % millionth)
        let digits = String(part)
        let fractionText = String(("000000" + digits).suffix(maxFractionDigits))
        return .success(text(integer: String(whole), fraction: part == 0 ? "" : fractionText))
    }
}
