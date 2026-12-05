/// The largest count the app takes from a node: 2^53 - 1, the largest whole number the web client keeps exact (it reads every JSON number as a double).
/// A count past it is not a count a node counted, and it is where sums of counts stop being safe: the buckets of a series, the shares of a plan and the
/// kinds of merged pull requests are added up, and with every term at most this and a few dozen terms the sum cannot pass `Int.max`.
///
/// What the app does with numbers from a node goes through here, so that no sum, difference or conversion of one can end the app: a sum that would pass
/// the range of `Int` stops at its end, a difference never goes below 0, and a `Double` that no `Int` holds (a number past the range of `Int`, an infinity) is the
/// nearest `Int`. `WireArithmeticGuardTests` reads the sources for the plain `Int(_:)` of a `Double` and the plain fold that these replace.
public enum WireNumber {
    public static let maxCount = 9_007_199_254_740_991

    public static func isCount(_ value: Int) -> Bool {
        (0...maxCount).contains(value)
    }

    /// `value` rounded by `rule` as an `Int`: the nearest one when it is past the range of `Int`, and 0 for a number that is not one.
    public static func rounded(_ value: Double, _ rule: FloatingPointRoundingRule = .toNearestOrAwayFromZero) -> Int {
        let whole = value.rounded(rule)
        if whole.isNaN { return 0 }
        if whole >= Double(Int.max) { return Int.max }
        if whole <= Double(Int.min) { return Int.min }
        return Int(whole)
    }

    /// The sum of `values`, which stops at `Int.max` or `Int.min` when it would pass them.
    public static func sum<Values: Sequence>(_ values: Values) -> Int where Values.Element == Int {
        values.reduce(0) { adding($0, $1) }
    }

    /// `first + second`, which stops at `Int.max` or `Int.min` when it would pass them.
    public static func adding(_ first: Int, _ second: Int) -> Int {
        let (result, overflowed) = first.addingReportingOverflow(second)
        return overflowed ? (second > 0 ? Int.max : Int.min) : result
    }

    /// What is left of `total` after `parts`: never below 0, and no overflow for any counts.
    public static func remaining(_ total: Int, less parts: Int...) -> Int {
        let taken = sum(parts)
        let (result, overflowed) = total.subtractingReportingOverflow(taken)
        return overflowed ? 0 : max(0, result)
    }

    /// `ceil(total × percent / 100)` for a `percent` of 0 to 100, with no product that passes `Int.max`.
    public static func share(of total: Int, percent: Int) -> Int {
        let percent = min(max(percent, 0), 100)
        let (whole, rest) = (total / 100, total % 100)
        return adding(whole * percent, (rest * percent + 99) / 100)
    }
}
