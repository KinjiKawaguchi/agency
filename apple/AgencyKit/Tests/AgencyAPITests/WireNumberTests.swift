@testable import AgencyAPI
import Testing

@Suite("Numbers from a node are added, taken from and converted without a trap")
struct WireNumberTests {
    @Test("a Double that no Int holds is the nearest Int, and a number that is none is 0")
    func rounding() {
        #expect(WireNumber.rounded(1e308) == Int.max)
        #expect(WireNumber.rounded(-1e308) == Int.min)
        #expect(WireNumber.rounded(.infinity) == Int.max)
        #expect(WireNumber.rounded(-.infinity) == Int.min)
        #expect(WireNumber.rounded(Double(Int.max)) == Int.max, "2^63 is past Int.max")
        #expect(WireNumber.rounded(Double(Int.min)) == Int.min)
        #expect(WireNumber.rounded(.nan) == 0)
        #expect(WireNumber.rounded(Double(WireNumber.maxCount)) == WireNumber.maxCount)
    }

    @Test("a Double in range is rounded by the rule asked for")
    func rules() {
        #expect(WireNumber.rounded(2.5) == 3)
        #expect(WireNumber.rounded(-2.5) == -3)
        #expect(WireNumber.rounded(2.1, .up) == 3)
        #expect(WireNumber.rounded(2.9, .down) == 2)
        #expect(WireNumber.rounded(2.9, .towardZero) == 2)
        #expect(WireNumber.rounded(0) == 0)
    }

    @Test("a sum that would pass the range of Int stops at its end")
    func sums() {
        #expect(WireNumber.sum([Int]()) == 0)
        #expect(WireNumber.sum([1, 2, 3]) == 6)
        #expect(WireNumber.sum([Int.max, 1]) == Int.max)
        #expect(WireNumber.sum([Int.max, Int.max, Int.max]) == Int.max)
        #expect(WireNumber.sum([Int.min, -1]) == Int.min)
        #expect(WireNumber.sum([WireNumber.maxCount, WireNumber.maxCount]) == 2 * WireNumber.maxCount)
        #expect(WireNumber.sum(Array(repeating: WireNumber.maxCount, count: 4_096)) == Int.max, "4,096 counts at the most a node says pass Int.max")
        #expect(WireNumber.adding(Int.max, Int.max) == Int.max)
        #expect(WireNumber.adding(Int.min, Int.min) == Int.min)
    }

    @Test("what is left is never below 0, whatever the counts are")
    func remainders() {
        #expect(WireNumber.remaining(10, less: 2, 3) == 5)
        #expect(WireNumber.remaining(10, less: 10) == 0)
        #expect(WireNumber.remaining(2, less: 5) == 0, "counts that overlap")
        #expect(WireNumber.remaining(10) == 10)
        #expect(WireNumber.remaining(Int.max, less: Int.max, Int.max, Int.max) == 0)
        #expect(WireNumber.remaining(Int.min, less: Int.max) == 0, "a difference that passes Int.min")
        #expect(WireNumber.remaining(Int.max, less: 1) == Int.max - 1)
        #expect(WireNumber.remaining(WireNumber.maxCount, less: WireNumber.maxCount, WireNumber.maxCount) == 0)
    }

    @Test("the rank of a percentile is ceil(total × percent / 100), with no product that passes Int.max")
    func shares() {
        for total in [0, 1, 7, 99, 100, 101, 12_345, 1_000_003] {
            for percent in [0, 1, 50, 95, 99, 100] {
                #expect(WireNumber.share(of: total, percent: percent) == (total * percent + 99) / 100, "\(percent)% of \(total)")
            }
        }
        #expect(WireNumber.share(of: Int.max, percent: 100) == Int.max)
        #expect(WireNumber.share(of: Int.max, percent: 99) == Int.max / 100 * 99 + (Int.max % 100 * 99 + 99) / 100)
        #expect(WireNumber.share(of: Int.max / 2, percent: 99) > 0)
        #expect(WireNumber.share(of: 1_000, percent: 150) == 1_000, "a percent past 100 is 100")
        #expect(WireNumber.share(of: 1_000, percent: -5) == 0, "a percent below 0 is 0")
    }
}
