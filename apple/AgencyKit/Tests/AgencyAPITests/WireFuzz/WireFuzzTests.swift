@testable import AgencyAPI
import AgencyProtocol
import Foundation
import Testing

/// Any bytes from the node decode or fail, never crash (agency#2308, item 3).
///
/// Every type the app decodes from a node's answer is fed what the node could send and what it should not: the fixtures with fields dropped, values of the wrong type, huge
/// numbers, text that is not JSON, deep nesting, long strings, lone surrogate escapes and bytes that are not UTF-8, values of other types put in, and JSON made at random from
/// the names the fixtures use. Each input must give a value or an error. A trap (a force unwrap, an integer that overflows, an index out of range) ends the process, so that is
/// the failure: the run's last line names the case.
///
/// The inputs come from a seeded generator, so a failure is made again:
///
///     AGENCY_FUZZ_SEED=<hex>     the run's seed (printed at the start of every run; the default is fixed, so CI runs the same inputs each time)
///     AGENCY_FUZZ_CASES=<n>      cases for each type (default 400)
///     AGENCY_FUZZ_EDGE_STRIDE=<n> only every nth input of the edge pass of each fixture, and always the ones that set every number of it at once (default 1: all of them). A pull request
///                                that changes nothing the fuzz reads sets 40 cases and a stride of 8 (apple/scripts/fuzz-size.sh), because a debug build decodes about 85,000 inputs in 76 s
///                                on 4 cores and holds every one of them; the run after a push to main and the nightly one (apple-optimized.yml) set nothing, so they run it all
///     AGENCY_FUZZ_TYPE=<name>    only this type, with AGENCY_FUZZ_CASE=<n> only this case, whose bytes are written to stderr
///     AGENCY_FUZZ_LOG=1          every case is named on stderr before it is decoded, so that after a trap the last line is the case (`fuzz-edge` lines are the edge pass, which
///                                needs no seed: its cases are the same on every run, in the order of the fixtures)
struct WireFuzzTests {
    static let environment = ProcessInfo.processInfo.environment
    static let seed = environment["AGENCY_FUZZ_SEED"].flatMap { UInt64($0, radix: 16) } ?? 0xA6E7_C0DE_2308
    static let cases = environment["AGENCY_FUZZ_CASES"].flatMap(Int.init) ?? 400
    static let edgeStride = environment["AGENCY_FUZZ_EDGE_STRIDE"].flatMap(Int.init).map { max(1, $0) } ?? 1

    @Test("the fixtures of each type decode as that type", arguments: WireType.all.filter { !$0.fixtures.isEmpty })
    func fixturesDecode(wireType: WireType) throws {
        for name in wireType.fixtures {
            let outcome = wireType.decode(Data(try FixtureFiles.tree(name).bytes()))
            #expect(outcome == .value, "testdata/\(name).json is not a good answer for \(wireType.name)")
        }
    }

    @Test("a byte that no node sent decodes or fails, and the same way each time", arguments: WireType.all)
    func neverTraps(wireType: WireType) throws {
        let fixtures = try wireType.fixtures.map { try FixtureFiles.tree($0) }
        let keys = Array(Set(try Self.allFixtureKeys())).sorted()
        let only = Self.environment["AGENCY_FUZZ_TYPE"]
        guard only == nil || only == wireType.name else { return }
        let log = Self.environment["AGENCY_FUZZ_LOG"] != nil
        var outcomes: [Outcome: Int] = [:]
        for index in Self.environment["AGENCY_FUZZ_CASE"].flatMap(Int.init).map({ [$0] }) ?? Array(0..<Self.cases) {
            var generator = SeededGenerator.forCase(seed: Self.seed, type: wireType.name, index: index)
            let bytes = FuzzInput.make(fixtures: fixtures, keys: keys, using: &generator)
            if log || Self.environment["AGENCY_FUZZ_CASE"] != nil {
                FileHandle.standardError.write(Data("fuzz \(wireType.name) seed \(String(Self.seed, radix: 16)) case \(index): \(bytes.count) bytes\n".utf8))
            }
            if Self.environment["AGENCY_FUZZ_CASE"] != nil {
                FileHandle.standardError.write(Data(bytes.prefix(4000)) + Data("\n".utf8))
            }
            let outcome = wireType.decode(Data(bytes))
            #expect(outcome != .unstable, "\(wireType.name) case \(index) (seed \(String(Self.seed, radix: 16))) decoded to two different answers")
            outcomes[outcome, default: 0] += 1
        }
        // A run that only ever refused, or only ever took, checks nothing about the other half.
        if only == nil, !fixtures.isEmpty {
            #expect(outcomes[.value, default: 0] > 0, "\(wireType.name): no mutated input was taken; the mutations are too hard to test the types' own code")
            #expect(outcomes[.refused, default: 0] > 0, "\(wireType.name): no mutated input was refused")
        }
    }

    @Test("every value of a fixture at its edges decodes or fails, and the same way each time", arguments: WireType.all.filter { !$0.fixtures.isEmpty })
    func edgesNeverTrap(wireType: WireType) throws {
        guard Self.environment["AGENCY_FUZZ_TYPE"] == nil || Self.environment["AGENCY_FUZZ_TYPE"] == wireType.name else { return }
        let log = Self.environment["AGENCY_FUZZ_LOG"] != nil
        var index = 0
        for name in wireType.fixtures {
            for input in Edges.sampled(Edges.inputs(of: try FixtureFiles.tree(name)), every: Self.edgeStride) {
                if log { FileHandle.standardError.write(Data("fuzz-edge \(wireType.name) \(name) case \(index)\n".utf8)) }
                #expect(wireType.decode(Data(input.bytes())) != .unstable, "\(wireType.name) edge case \(index) of testdata/\(name).json decoded to two different answers")
                index += 1
            }
        }
    }

    @Test("a sampled edge pass keeps every nth input and always the first ones, and a stride of 1 is all of them")
    func sampling() {
        let inputs = (0..<100).map { Json.number(String($0)) }
        #expect(Edges.sampled(inputs, every: 1).count == 100)
        #expect(Edges.sampled(inputs, every: 0).count == 100, "a stride that is none is all of them")
        let sampled = Edges.sampled(inputs, every: 8)
        #expect(sampled.prefix(Edges.numbers.count).map { "\($0)" } == inputs.prefix(Edges.numbers.count).map { "\($0)" }, "the inputs that set every number at once are always run")
        #expect(sampled.count == Edges.numbers.count + (Edges.numbers.count..<100).filter { $0 % 8 == 0 }.count)
        #expect(Edges.sampled([], every: 8).isEmpty)
    }

    private static func allFixtureKeys() throws -> [String] {
        try WireType.all.flatMap(\.fixtures).flatMap { try FixtureFiles.tree($0).keys() }
    }
}

enum FixtureFiles {
    /// A fixture's value: `testdata/<name>.json` of the repository; with `<name>:a.b`, the member `a.b` inside it (a part of an answer that a type of its own reads); or, when it starts
    /// with `{` or `[`, the JSON it is itself (for an answer no file of `testdata/` has an example of).
    static func tree(_ spec: String) throws -> Json {
        if spec.hasPrefix("{") || spec.hasPrefix("[") { return try Json.parse(Data(spec.utf8)) }
        let parts = spec.split(separator: ":", maxSplits: 1).map(String.init)
        var value = try Json.parse(data(parts[0]))
        for member in (parts.count > 1 ? parts[1].split(separator: ".").map(String.init) : []) {
            guard case .object(let members) = value, let found = members.first(where: { $0.key == member }) else { throw CocoaError(.fileReadCorruptFile) }
            value = found.value
        }
        return value
    }

    /// `testdata/<name>.json` of the repository, found from this file upwards.
    static func data(_ name: String, from file: String = #filePath) throws -> Data {
        var url = URL(fileURLWithPath: file)
        while url.path != "/" {
            url.deleteLastPathComponent()
            let candidate = url.appendingPathComponent("testdata/\(name).json")
            if FileManager.default.fileExists(atPath: candidate.path) { return try Data(contentsOf: candidate) }
        }
        throw CocoaError(.fileNoSuchFile)
    }
}
