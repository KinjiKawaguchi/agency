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

@Suite("The reading of a read in parts is whole only when every part is")
struct ReadingOfPartsTests {
    typealias Words = Reading<[String], String>

    private static func reading(of parts: [(String, Words)]) -> Reading<[ReadPart<String, [String]>], String> {
        readingOfParts(parts.map { (part: $0.0, reading: $0.1) })
    }

    @Test("no parts is whole: an org with no teams has no tasks")
    func noPartsIsWhole() {
        #expect(Self.reading(of: []) == .complete([]))
    }

    @Test("every part read is whole, in the parts' order")
    func everyPartRead() {
        #expect(Self.reading(of: [("a", .complete(["1"])), ("b", .complete([]))]) == .complete([ReadPart(part: "a", value: ["1"]), ReadPart(part: "b", value: [])]))
    }

    @Test("some parts read and one not is partial, naming it and why; a part that is itself partial is named too")
    func someMissing() {
        let result = Self.reading(of: [
            ("a", .complete(["1"])),
            ("b", .unreadable(failures: [ReadFailure(why: "503")])),
            ("c", .partial(readSoFar: ["3"], missing: [Missing(part: "x", state: .loading)])),
            ("d", .loading),
        ])
        #expect(result == .partial(
            readSoFar: [ReadPart(part: "a", value: ["1"]), ReadPart(part: "c", value: ["3"])],
            missing: [Missing(part: "b", state: .unreadable, why: "503"), Missing(part: "c", state: .partial), Missing(part: "d", state: .loading)]
        ))
    }

    @Test("nothing read is loading while any part is asked, and unreadable once every part has failed, with the part on each failure")
    func nothingRead() {
        #expect(Self.reading(of: [("a", .loading), ("b", .unreadable(failures: [ReadFailure(why: "503")]))]) == .loading)
        #expect(Self.reading(of: [("a", .unreadable(failures: [ReadFailure(why: "503")])), ("b", .unreadable(failures: [ReadFailure(why: "403")]))])
            == .unreadable(failures: [ReadFailure(part: "a", why: "503"), ReadFailure(part: "b", why: "403")]))
    }
}
