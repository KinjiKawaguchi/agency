@testable import AgencyAPI
@testable import AgencyModel
import Foundation
import Testing

@Suite("The limit an owner types for a rule")
struct LimitEntryTests {
    private func limit(_ typed: String, _ unit: String = "count", _ duration: LimitEntry.Unit = .second) -> Result<String?, LimitEntry.Problem> {
        LimitEntry.limit(from: typed, unit: unit, duration: duration)
    }

    @Test("nothing typed is no limit of the owner's own, spaces are not a limit")
    func empty() {
        #expect(limit("") == .success(nil))
        #expect(limit("  \n") == .success(nil))
    }

    @Test("a figure is sent in the node's one form: no leading zero, no zero at the end of the fraction, no point left over")
    func oneForm() {
        #expect(limit("003") == .success("3"))
        #expect(limit("0") == .success("0"))
        #expect(limit("000") == .success("0"))
        #expect(limit("95", "percent") == .success("95"))
        #expect(limit("95.50", "percent") == .success("95.5"))
        #expect(limit("1.0", "ratio") == .success("1"))
        #expect(limit("0.25", "ratio") == .success("0.25"))
        #expect(limit("0.000001", "ratio") == .success("0.000001"))
    }

    @Test("the digits a Japanese keyboard types and the spaces around them are read as the plain ones")
    func fullWidth() {
        #expect(limit(" １２ ") == .success("12"))
        #expect(limit("９５．５", "percent") == .success("95.5"))
    }

    @Test("a text that is not a plain non-negative figure is refused: a sign, an exponent, a comma, a bare point, a word")
    func notANumber() {
        for typed in ["-3", "+3", "1e3", "1,000", ".5", "5.", "1.2.3", "abc", "3件", "٣", "5\u{301}"] {
            #expect(limit(typed, "percent") == .failure(.notANumber), "\(typed)")
        }
    }

    @Test("a count is a whole number, and a fraction on it is refused for its own reason")
    func count() {
        #expect(limit("3.5") == .failure(.notWhole))
        #expect(limit("3.0") == .failure(.notWhole))
        #expect(limit("3.5", "percent") == .success("3.5"))
    }

    @Test("more digits than the node takes are refused: 15 before the point, 6 after it")
    func range() {
        #expect(limit(String(repeating: "9", count: 15)) == .success(String(repeating: "9", count: 15)))
        #expect(limit(String(repeating: "9", count: 16)) == .failure(.outOfRange))
        #expect(limit("1.1234567", "ratio") == .failure(.outOfRange))
        #expect(limit("1.123456", "ratio") == .success("1.123456"))
    }

    @Test("a duration is typed in the unit chosen and sent in seconds, worked out exactly")
    func durations() {
        #expect(limit("90", "seconds", .second) == .success("90"))
        #expect(limit("5", "seconds", .minute) == .success("300"))
        #expect(limit("2", "seconds", .hour) == .success("7200"))
        #expect(limit("1", "seconds", .day) == .success("86400"))
        #expect(limit("1.5", "seconds", .hour) == .success("5400"))
        #expect(limit("0.1", "seconds", .minute) == .success("6"))
        #expect(limit("0.000001", "seconds", .second) == .success("0.000001"))
        #expect(limit("0.0000011", "seconds", .minute) == .failure(.outOfRange))
        #expect(limit("0.000001", "seconds", .minute) == .success("0.00006"))
    }

    @Test("a duration too large for the exact work is refused, not wrapped")
    func durationRange() {
        #expect(limit("99999999", "seconds", .day) == .failure(.outOfRange))
        #expect(limit("9999999", "seconds", .day) == .success("863999913600"))
    }

    @Test("a limit the node holds is shown whole in the largest unit that holds it exactly, and says the same when typed back")
    func shown() {
        #expect(LimitEntry.entry(of: "86400", unit: "seconds") == ("1", .day))
        #expect(LimitEntry.entry(of: "172800", unit: "seconds") == ("2", .day))
        #expect(LimitEntry.entry(of: "7200", unit: "seconds") == ("2", .hour))
        #expect(LimitEntry.entry(of: "300", unit: "seconds") == ("5", .minute))
        #expect(LimitEntry.entry(of: "90", unit: "seconds") == ("90", .second))
        #expect(LimitEntry.entry(of: "0", unit: "seconds") == ("0", .second))
        #expect(LimitEntry.entry(of: "5400.5", unit: "seconds") == ("5400.5", .second))
        #expect(LimitEntry.entry(of: "95.5", unit: "percent") == ("95.5", .second))
        for held in ["86400", "7200", "300", "90", "5400.5", "0.000001"] {
            let shown = LimitEntry.entry(of: held, unit: "seconds")
            #expect(limit(shown.text, "seconds", shown.duration) == .success(held), "\(held)")
        }
    }
}
