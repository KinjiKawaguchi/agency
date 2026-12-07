import AgencyAPI
import Foundation

/// A span of time as the web client writes it in Japanese: 分 under an hour, 時間 under two days, 日 above.
public enum DurationFormat {
    private static let secondsPerMinute = 60.0
    private static let secondsPerHour = 3_600.0
    private static let secondsPerDay = 86_400.0

    /// The smallest of 1, 2, 5 times a power of ten that is at least `value`; 1 for nothing, so an empty chart still has an axis.
    static func niceMax(_ value: Double) -> Double {
        guard value > 0 else { return 1 }
        let magnitude = pow(10, floor(log10(value)))
        let step = [1.0, 2, 5, 10].first { $0 * magnitude >= value } ?? 10
        return step * magnitude
    }

    /// One decimal under ten, none above, and no trailing ".0": 0.5, 1.2, 12.
    static func tidy(_ value: Double) -> String {
        if value >= 10 { return String(WireNumber.rounded(value)) }
        let tenths = (value * 10).rounded() / 10
        return tenths == tenths.rounded() ? String(WireNumber.rounded(tenths)) : String(tenths)
    }

    public static func text(_ seconds: Double) -> String {
        if seconds < secondsPerHour { return "\(WireNumber.rounded(seconds / secondsPerMinute))分" }
        if seconds < 2 * secondsPerDay { return tidy(seconds / secondsPerHour) + "時間" }
        return tidy(seconds / secondsPerDay) + "日"
    }

    /// An axis for spans: its top is a round number of one unit (minutes, hours or days), and every tick is written in that unit.
    public struct Axis: Equatable, Sendable {
        /// The top of the axis, in seconds.
        public let max: Double
        let size: Double
        let label: String

        public func text(_ seconds: Double) -> String { tidy(seconds / size) + label }
    }

    public static func axis(upTo maxSeconds: Double) -> Axis {
        let unit: (size: Double, label: String) =
            maxSeconds < secondsPerHour ? (secondsPerMinute, "分")
            : maxSeconds <= 2 * secondsPerDay ? (secondsPerHour, "時間")
            : (secondsPerDay, "日")
        return Axis(max: niceMax(maxSeconds / unit.size) * unit.size, size: unit.size, label: unit.label)
    }
}
