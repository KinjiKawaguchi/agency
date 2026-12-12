import AgencyAPI
import Foundation

/// Numbers and times as the web client writes them in Japanese.
public enum JaFormat {
    /// `62%` from 62.
    public static func percent(_ value: Double) -> String { "\(WireNumber.rounded(value))%" }

    /// `1.2K`, `3.4M`, `5.67B`; a plain number below a thousand.
    public static func compact(_ value: Int) -> String {
        let number = Double(value)
        if number >= 1e9 { return String(format: "%.2fB", number / 1e9) }
        if number >= 1e6 { return String(format: "%.1fM", number / 1e6) }
        if number >= 1e3 { return String(format: "%.1fK", number / 1e3) }
        return String(value)
    }

    /// US dollars: cents under 10, whole dollars up to 1000, then grouped thousands.
    public static func money(_ usd: Double) -> String {
        if usd >= 1000 { return "$" + (grouped(WireNumber.rounded(usd))) }
        return "$" + String(format: usd >= 10 ? "%.0f" : "%.2f", usd)
    }

    /// `11月25日 15:00`.
    public static func dateTime(_ date: Date, in timeZone: TimeZone = .current) -> String {
        formatter("M月d日 H:mm", timeZone).string(from: date)
    }

    /// `2026年12月3日`: a day with its year, as the web's `dayWithYear` says it.
    public static func dayWithYear(_ date: Date, in timeZone: TimeZone = .current) -> String {
        formatter("yyyy年M月d日", timeZone).string(from: date)
    }

    /// `12/6 21:10`: a time of the last read of a plugin, as its panel says it.
    public static func slashDateTime(_ date: Date, in timeZone: TimeZone = .current) -> String {
        formatter("M/d H:mm", timeZone).string(from: date)
    }

    /// The time left until `date`, in its two largest parts, as the web's `remaining` says it: `2 日 5 時間` from a day on, else `5 時間 30 分`, and `1 分` for less than a minute that is left.
    public static func remaining(until date: Date, now: Date) -> String {
        let left = max(0, date.timeIntervalSince(now))
        let (bigSize, bigUnit, smallSize, smallUnit) = left >= 86_400 ? (86_400.0, "日", 3_600.0, "時間") : (3_600.0, "時間", 60.0, "分")
        let big = WireNumber.rounded(left / bigSize, .down)
        let small = WireNumber.rounded(left.truncatingRemainder(dividingBy: bigSize) / smallSize, .down)
        let parts = [big > 0 ? "\(big) \(bigUnit)" : nil, small > 0 ? "\(small) \(smallUnit)" : nil].compactMap { $0 }
        return parts.isEmpty ? "\(left > 0 ? 1 : 0) 分" : parts.joined(separator: " ")
    }

    /// `15:00`: the time of day, as the web's clock says it.
    public static func clock(_ date: Date, in timeZone: TimeZone = .current) -> String {
        formatter("H:mm", timeZone).string(from: date)
    }

    /// `11月25日` from `2026-11-25`; the text as it is when it is not a date.
    public static func shortDate(_ day: String) -> String {
        let parts = day.split(separator: "-").compactMap { Int($0) }
        guard parts.count == 3 else { return day }
        return "\(parts[1])月\(parts[2])日"
    }

    /// `1,234`.
    public static func integer(_ value: Int) -> String { grouped(value) }

    /// Names one after another, as a Japanese sentence lists them (`Intl.ListFormat` of `ja` on the web).
    public static func list(_ names: [String]) -> String { names.joined(separator: "、") }

    private static func grouped(_ value: Int) -> String {
        let digits = String(value)
        return digits.enumerated().map { index, digit in
            (digits.count - index).isMultiple(of: 3) && index > 0 ? ",\(digit)" : "\(digit)"
        }.joined()
    }

    private static func formatter(_ format: String, _ timeZone: TimeZone) -> DateFormatter {
        let formatter = DateFormatter()
        formatter.locale = Locale(identifier: "ja_JP")
        formatter.timeZone = timeZone
        formatter.dateFormat = format
        return formatter
    }
}
