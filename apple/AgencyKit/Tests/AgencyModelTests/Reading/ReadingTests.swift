import Testing

@testable import AgencyModel

@Suite("A reading says what a screen has of a read")
struct ReadingTests {
    typealias Words = Reading<[String], String>

    private static let partial: Words = .partial(readSoFar: ["a"], missing: [Missing(part: "team", state: .loading)])
    private static let readings: [(name: String, reading: Words)] = [
        ("loading", .loading),
        ("partial", partial),
        ("unreadable", .unreadable(failures: [ReadFailure(why: "503")])),
        ("complete", .complete(["a", "b"])),
    ]

    @Test("only the whole is counted: loading, partial and unreadable have no number, not 0")
    func countsOnlyTheWhole() {
        for (name, reading) in Self.readings {
            #expect(reading.countOf(\.count) == (name == "complete" ? 2 : nil), "\(name)")
        }
        #expect(Words.complete([]).countOf(\.count) == 0, "an empty whole is 0")
    }

    @Test("only the whole has a value, so an empty line is drawn from it alone")
    func wholeIsTheWholesOnly() {
        #expect(Self.readings.compactMap { $0.reading.whole }.count == 1)
        #expect(Words.complete([], refreshFailed: "503").whole == [])
    }

    @Test("mapping works on what there is, and keeps the case, the missing parts and the failure")
    func mapKeepsTheCase() {
        let upper = { (words: [String]) in words.map { $0.uppercased() } }
        #expect(Words.loading.map(upper) == .loading)
        #expect(Self.partial.map(upper) == .partial(readSoFar: ["A"], missing: [Missing(part: "team", state: .loading)]))
        #expect(Words.unreadable(failures: [ReadFailure(why: "503")]).map(upper) == .unreadable(failures: [ReadFailure(why: "503")]))
        #expect(Words.complete(["a"], refreshFailed: "503").map(upper) == .complete(["A"], refreshFailed: "503"))
    }
}
