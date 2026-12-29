import AgencyAPI
import Foundation

/// A KPI's numbers written by its unit. Money keeps its own currency, whatever it is, and is never converted; a percent is
/// the number as it is (it may be above 100 or below 0, and is never clipped); a duration is written as the evaluation
/// writes one. A number of a unit this app does not know is written as a plain number.
public enum OutcomeFormat {
    private static let locale = Locale(identifier: "ja_JP")

    private static func plain(_ value: Double, fractionDigits: Int, signed: Bool = false) -> String {
        let formatter = NumberFormatter()
        formatter.locale = locale
        formatter.numberStyle = .decimal
        formatter.minimumFractionDigits = 0
        formatter.maximumFractionDigits = fractionDigits
        formatter.roundingMode = .halfUp
        formatter.usesGroupingSeparator = true
        if signed {
            formatter.positivePrefix = "+"
            formatter.negativePrefix = "-"
        }
        return formatter.string(from: NSNumber(value: value)) ?? "\(value)"
    }

    private static func money(_ value: Double, currency: String, signed: Bool) -> String {
        let formatter = NumberFormatter()
        formatter.locale = locale
        formatter.numberStyle = .currency
        formatter.currencyCode = currency
        formatter.roundingMode = .halfUp
        // The web writes the yen with its full-width sign in Japanese (`testdata/kpi-value-texts.json`).
        if currency == "JPY" { formatter.currencySymbol = "￥" }
        if signed {
            let symbol = formatter.currencySymbol ?? currency
            formatter.positivePrefix = "+" + symbol
            formatter.negativePrefix = "-" + symbol
        }
        return formatter.string(from: NSNumber(value: value)) ?? "\(value) \(currency)"
    }

    /// A number as the KPI's unit writes it.
    public static func value(_ value: Double, unit: Kpi.Unit) -> String {
        switch unit {
        case .money(let currency): money(value, currency: currency, signed: false)
        case .percent: plain(value, fractionDigits: 2) + "%"
        case .count, .unknown: plain(value, fractionDigits: 2)
        case .ratio: plain(value, fractionDigits: 2) + "×"
        case .seconds: (value < 0 ? "−" : "") + DurationFormat.text(abs(value))
        }
    }

    /// A change between two numbers of the unit, with its sign, as the web's `formatKpiChange` writes it (`testdata/kpi-change-texts.json`): `+4ポイント` for a percent, `+￥150,000` for money,
    /// `−3` with the minus sign of the web (U+2212). A change that is written as nothing in the unit (a fraction of a yen, a thousandth of a point) has no sign, because a sign would say
    /// a direction the number does not have.
    public static func change(_ change: Double, unit: Kpi.Unit) -> String {
        let shown = changeSize(change, unit: unit)
        return (isNothing(shown) ? "" : change > 0 ? "+" : "\u{2212}") + shown
    }

    /// How large a change is, in the unit and without its direction (`4ポイント`, `3`): for a sentence that says the direction in words.
    public static func changeSize(_ change: Double, unit: Kpi.Unit) -> String {
        switch unit {
        case .percent: plain(abs(change), fractionDigits: 2) + Ja.Outcomes.points
        case .money, .count, .ratio, .seconds, .unknown: value(abs(change), unit: unit)
        }
    }

    /// A day `YYYY-MM-DD` as it is read in Japanese: `11月20日` in the year of `reference` (the web's short date), and with its
    /// year (`2025年12月3日`) in another year, or when there is no reference; anything else as it came.
    public static func day(_ iso: String, relativeTo reference: String? = nil) -> String {
        let parts = iso.split(separator: "-")
        guard parts.count == 3, let year = Int(parts[0]), let month = Int(parts[1]), let day = Int(parts[2]) else { return iso }
        let referenceYear = reference.flatMap { $0.split(separator: "-").first }.flatMap { Int($0) }
        return referenceYear == year ? "\(month)月\(day)日" : "\(year)年\(month)月\(day)日"
    }

    /// Whether a written number is zero: it has no digit but 0 (so `+0`, `0%`, `0分` and `-0.00` are, and `+0.5` is not).
    static func isNothing(_ text: String) -> Bool {
        !text.contains { $0.isASCII && $0.isNumber && $0 != "0" }
    }

    /// A share written as a whole percent, as the web's `fmt.percent` does: 12.5 is "13%".
    public static func wholePercent(_ value: Double) -> String { plain(value, fractionDigits: 0) + "%" }

    /// A change as a share of where it began, with its sign (`+10%`); none when it began at 0.
    public static func changeRatio(from: Double, to: Double) -> String? {
        guard from != 0 else { return nil }
        let share = (to - from) / abs(from) * 100
        return plain(share, fractionDigits: 1, signed: true) + "%"
    }
}
