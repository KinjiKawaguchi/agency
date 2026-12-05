/// The largest count the app takes from a node: 2^53 - 1, the largest whole number the web client keeps exact (it reads every JSON number as a double).
/// A count past it is not a count a node counted, and it is where sums of counts stop being safe: the buckets of a series, the shares of a plan and the
/// kinds of merged pull requests are added up, and with every term at most this and a few dozen terms the sum cannot pass `Int.max`.
enum WireNumber {
    static let maxCount = 9_007_199_254_740_991

    static func isCount(_ value: Int) -> Bool {
        (0...maxCount).contains(value)
    }
}
