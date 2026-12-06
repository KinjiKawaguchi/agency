import Foundation

/// What the node could send in place of a value, and what a hand or a fault could make of a value it did send. Every pool is fixed text, so the same seed makes
/// the same input everywhere.
enum Pools {
    /// Numbers a decoder must take or refuse: the edges of the 64-bit integers, past them, doubles that overflow or underflow, and a sign without a value.
    static let numbers: [String] = [
        "0", "-0", "1", "-1", "0.1", "-1.5e10", "1.5", "2147483647", "2147483648", "4294967295", "4294967296",
        "9007199254740993", "9223372036854775807", "9223372036854775808", "-9223372036854775808", "-9223372036854775809",
        "18446744073709551615", "18446744073709551616", "123456789012345678901234567890", "1.7976931348623157e308", "4.9e-324",
        "1e999", "-1e999", "1e-999", "1E400", "0e0", "1e308", "-1e308", "0.000000000000000000000000000001", "99999999999999999999999999999999999999.9",
    ]

    /// Text that is not a JSON value, in the places where a value stands.
    static let notJson: [String] = [
        "NaN", "Infinity", "-Infinity", "01", "+1", ".5", "1.", "0x10", "1e", "--1", "'text'", "undefined", "tru", "nul", "[", "]", "{", "}", ",", ":", "\"", "\\", "//", "/*",
    ]

    /// Strings that break what reads text: escapes of surrogates that are alone or in the wrong order, a null character, an escape that is cut or has no meaning,
    /// bytes that are not UTF-8 (overlong, a surrogate written in UTF-8, past U+10FFFF, cut in the middle), and characters that change how text is shown.
    static let rawStrings: [[UInt8]] = [
        quoted("\\ud800"), quoted("\\udc00"), quoted("\\ud800\\ud800"), quoted("\\udc00\\ud800"), quoted("a\\ud800b"), quoted("\\ud83d"), quoted("\\ud83d\\u0041"),
        quoted("\\ud83d\\ude00"), quoted("\\udbff\\udfff"), quoted("\\u0000"), quoted("a\\u0000b"), quoted("\\u"), quoted("\\u12"), quoted("\\uZZZZ"), quoted("\\x41"),
        quoted("\\"), quoted("\\/"), quoted("\\U0041"), quoted("\\ud800\\"), quoted("\\uD800\\uDC00\\uD800"),
        [0x22, 0xC0, 0xAF, 0x22], [0x22, 0xFF, 0xFE, 0x22], [0x22, 0xED, 0xA0, 0x80, 0x22], [0x22, 0xF4, 0x90, 0x80, 0x80, 0x22], [0x22, 0xE2, 0x82, 0x22], [0x22, 0xC3, 0x22],
        [0x22, 0x80, 0x22], [0x22, 0xF0, 0x9F, 0x22], [0x22, 0x0A, 0x22], [0x22, 0x09, 0x22], [0x22, 0x00, 0x22], [0x22, 0x1F, 0x22],
        Array("\"\u{202E}evil\u{202C}\"".utf8), Array("\"\u{200D}\u{200D}\u{200D}\"".utf8), Array("\"\u{FEFF}text\"".utf8), Array("\"e\u{0301}\u{0301}\u{0301}\u{0301}\"".utf8),
        Array("\"\u{1F469}\u{200D}\u{1F4BB}\u{FE0F}\"".utf8), Array("\"\u{10FFFF}\u{FFFF}\u{FFFE}\"".utf8), Array("\"\u{0085}\u{2028}\u{2029}\"".utf8), Array("\"\"".utf8),
    ]

    /// Short values of every kind, put in place of the one that was there.
    static let wrongValues: [Json] = [
        .null, .bool(true), .bool(false), .number("0"), .number("-1"), .number("1.5"), .string(""), .string("x"), .string("2026-12-04T00:00:00Z"), .array([]), .object([]),
        .array([.null]), .array([.string("x")]), .object([Json.Member(key: "x", value: .null)]),
    ]

    private static func quoted(_ inner: String) -> [UInt8] {
        [0x22] + Array(inner.utf8) + [0x22]
    }

    /// A string or a run of brackets of a size that could slow or break a reader.
    static func big(_ generator: inout SeededGenerator) -> Json {
        let size = generator.pick([1_000, 10_000, 100_000, 400_000])
        switch generator.below(6) {
        case 0: return .raw([0x22] + [UInt8](repeating: UInt8(ascii: "a"), count: size) + [0x22])
        case 1: return .raw([0x22] + Array(String(repeating: "\u{6F22}", count: size / 3).utf8) + [0x22])
        case 2: return .raw([0x22] + Array(String(repeating: "\\ud83d\\ude00", count: size / 12).utf8) + [0x22])
        case 3: return .raw([0x22] + Array(String(repeating: "e\u{0301}", count: size / 3).utf8) + [0x22])
        case 4: return .raw(Array(("[" + String(repeating: "1,", count: size / 2) + "1]").utf8))
        default: return .raw(Array(("\"" + String(repeating: "\\u0041", count: size / 6) + "\"").utf8))
        }
    }

    /// Arrays or objects inside each other, deeper than any reader's limit may be.
    static func deep(_ generator: inout SeededGenerator) -> Json {
        let depth = generator.pick([16, 64, 128, 511, 512, 513, 600, 1_000, 5_000, 50_000, 200_000])
        let open: String, close: String
        switch generator.below(3) {
        case 0: (open, close) = ("[", "]")
        case 1: (open, close) = ("{\"a\":", "}")
        default: (open, close) = (generator.chance(50) ? "[" : "{\"a\":", generator.chance(50) ? "]" : "}")
        }
        let tail = generator.pick(["1", "null", "\"x\"", ""])
        let text = String(repeating: open, count: depth) + tail + String(repeating: close, count: depth)
        return .raw(Array(text.utf8))
    }
}

// MARK: - Finding and changing a value inside a tree

extension Json {
    /// Where every value of the tree is: the index of the child to take at each step, from the root.
    func paths() -> [[Int]] {
        var found: [[Int]] = [[]]
        switch self {
        case .array(let items):
            for (index, item) in items.enumerated() { found += item.paths().map { [index] + $0 } }
        case .object(let members):
            for (index, member) in members.enumerated() { found += member.value.paths().map { [index] + $0 } }
        default: break
        }
        return found
    }

    func value(at path: [Int]) -> Json? {
        guard let step = path.first else { return self }
        switch self {
        case .array(let items): return items.indices.contains(step) ? items[step].value(at: Array(path.dropFirst())) : nil
        case .object(let members): return members.indices.contains(step) ? members[step].value.value(at: Array(path.dropFirst())) : nil
        default: return nil
        }
    }

    /// The tree with the value at the path put through `change` (the root itself when the path is empty). A path that is not there changes nothing.
    func changing(at path: [Int], _ change: (Json) -> Json) -> Json {
        guard let step = path.first else { return change(self) }
        let rest = Array(path.dropFirst())
        switch self {
        case .array(var items) where items.indices.contains(step):
            items[step] = items[step].changing(at: rest, change)
            return .array(items)
        case .object(var members) where members.indices.contains(step):
            members[step].value = members[step].value.changing(at: rest, change)
            return .object(members)
        default: return self
        }
    }

    /// The tree without the member or the item at the path.
    func removing(at path: [Int]) -> Json {
        guard let last = path.last else { return self }
        return changing(at: Array(path.dropLast())) { parent in
            switch parent {
            case .array(var items) where items.indices.contains(last):
                items.remove(at: last)
                return .array(items)
            case .object(var members) where members.indices.contains(last):
                members.remove(at: last)
                return .object(members)
            default: return parent
            }
        }
    }

    /// Every name of a member in the tree.
    func keys() -> [String] {
        switch self {
        case .array(let items): return items.flatMap { $0.keys() }
        case .object(let members): return members.flatMap { [$0.key] + $0.value.keys() }
        default: return []
        }
    }
}

// MARK: - The mutations

enum Mutation: CaseIterable {
    case dropMember, wrongType, hugeNumber, notJsonValue, deepNesting, bigValue, badString, splice, renameKey, duplicateKey, emptyContainer, swapValues, nullAll

    /// The tree after one change of this kind. `others` are the trees of the type's other fixtures, whose values are put in where they do not belong.
    func applied(to tree: Json, others: [Json], _ generator: inout SeededGenerator) -> Json {
        let paths = tree.paths()
        let path = generator.pick(paths)
        switch self {
        case .dropMember:
            return tree.removing(at: path)
        case .wrongType:
            let value = generator.pick(Pools.wrongValues)
            return tree.changing(at: path) { _ in value }
        case .hugeNumber:
            let number = generator.pick(Pools.numbers)
            return tree.changing(at: path) { _ in .number(number) }
        case .notJsonValue:
            let text = generator.pick(Pools.notJson)
            return tree.changing(at: path) { _ in .raw(Array(text.utf8)) }
        case .deepNesting:
            let nested = Pools.deep(&generator)
            return tree.changing(at: path) { _ in nested }
        case .bigValue:
            let big = Pools.big(&generator)
            return tree.changing(at: path) { _ in big }
        case .badString:
            let bytes = generator.pick(Pools.rawStrings)
            return tree.changing(at: path) { _ in .raw(bytes) }
        case .splice:
            guard !others.isEmpty else { return tree }
            let donor = generator.pick(others)
            let piece = donor.value(at: generator.pick(donor.paths())) ?? .null
            return tree.changing(at: path) { _ in piece }
        case .renameKey:
            let name = generator.pick(["", " ", "\u{0}", "ID", "Id", "idd", "id ", "\u{1F600}", "__proto__", "constructor"])
            return tree.changing(at: Array(path.dropLast())) { parent in
                guard case .object(var members) = parent, let index = path.last, members.indices.contains(index) else { return parent }
                members[index].key = name
                return .object(members)
            }
        case .duplicateKey:
            return tree.changing(at: Array(path.dropLast())) { parent in
                guard case .object(var members) = parent, let index = path.last, members.indices.contains(index) else { return parent }
                members.append(members[index])
                return .object(members)
            }
        case .emptyContainer:
            return tree.changing(at: path) { value in
                switch value {
                case .array: return .array([])
                case .object: return .object([])
                default: return value
                }
            }
        case .swapValues:
            let other = generator.pick(paths)
            let first = tree.value(at: path) ?? .null
            let second = tree.value(at: other) ?? .null
            return tree.changing(at: path) { _ in second }.changing(at: other) { _ in first }
        case .nullAll:
            return tree.changing(at: path) { value in
                switch value {
                case .array(let items): return .array(items.map { _ in .null })
                case .object(let members): return .object(members.map { Json.Member(key: $0.key, value: .null) })
                default: return value
                }
            }
        }
    }
}

// MARK: - Whole inputs

/// One input for a type: made only from the seed, the type, the case's number and the type's fixtures.
enum FuzzInput {
    /// What the node might send that is no fixture of any type, with the member names the type's fixtures use.
    static func random(keys: [String], _ generator: inout SeededGenerator, depth: Int = 0) -> Json {
        let leaves = depth >= 5
        switch generator.below(leaves ? 6 : 9) {
        case 0: return .null
        case 1: return .bool(generator.chance(50))
        case 2: return .number(generator.chance(60) ? String(Int.random(in: -1_000_000...1_000_000, using: &generator)) : generator.pick(Pools.numbers))
        case 3: return .string(generator.pick(["", "a", "team-1", "2026-12-04T09:30:00Z", "2026-12-04T09:30:00.123456789+09:00", "0", "-", "\u{1F600}", "\u{202E}", "Zoë"]))
        case 4: return .raw(generator.pick(Pools.rawStrings))
        case 5: return .number(String(Double.random(in: -1e12...1e12, using: &generator)))
        case 6: return .array((0..<generator.below(4)).map { _ in random(keys: keys, &generator, depth: depth + 1) })
        default:
            let count = generator.below(6)
            let members = (0..<count).map { _ in
                Json.Member(key: generator.chance(80) && !keys.isEmpty ? generator.pick(keys) : generator.pick(["x", "", "id", "name", "\u{0}"]), value: random(keys: keys, &generator, depth: depth + 1))
            }
            return .object(members)
        }
    }

    /// The bytes of case number `index` for a type with these fixtures.
    static func make(fixtures: [Json], keys: [String], using generator: inout SeededGenerator) -> [UInt8] {
        if fixtures.isEmpty || generator.chance(15) {
            return random(keys: keys, &generator).bytes()
        }
        var tree = generator.pick(fixtures)
        for _ in 0...generator.below(3) {
            tree = generator.pick(Mutation.allCases).applied(to: tree, others: fixtures, &generator)
        }
        var bytes = tree.bytes()
        if generator.chance(12) { bytes = corrupt(bytes, &generator) }
        return bytes
    }

    /// A cut, a changed byte, an inserted byte or a prefix, on the text as it stands.
    static func corrupt(_ bytes: [UInt8], _ generator: inout SeededGenerator) -> [UInt8] {
        guard !bytes.isEmpty else { return [UInt8(ascii: "{")] }
        var out = bytes
        let place = generator.below(out.count)
        switch generator.below(6) {
        case 0: out.removeSubrange(place...)
        case 1: out[place] = UInt8.random(in: 0...255, using: &generator)
        case 2: out.insert(UInt8.random(in: 0...255, using: &generator), at: place)
        case 3: out = [0xEF, 0xBB, 0xBF] + out
        case 4: out += Array("  \n".utf8) + out
        default: out.removeSubrange(..<place)
        }
        return out
    }
}

// MARK: - Every value at its edges

/// The inputs that need no luck: each value of a fixture in turn taken out, put as each kind of value, and, when it is a number or a text, as each of the worst ones; and each list
/// or object of numbers with all its numbers at the worst at once (two huge counts are what make a sum of them pass the range of an integer). Random cases find what this does not
/// think of, and this finds, on every run, what a random case may miss.
enum Edges {
    static let numbers = ["9223372036854775807", "9223372036854775808", "1e19", "-1", "9007199254740993", "1e308"]

    static let strings: [[UInt8]] = [
        Array("\"\\ud800\"".utf8), Array("\"\\udc00\"".utf8), Array("\"\\udc00\\ud800\"".utf8), Array("\"a\\u0000b\"".utf8), Array("\"\\ud83d\\u0041\"".utf8), Array("\"\\u12\"".utf8),
        [0x22, 0xC0, 0xAF, 0x22], [0x22, 0xED, 0xA0, 0x80, 0x22], [0x22, 0xF4, 0x90, 0x80, 0x80, 0x22], Array("\"\u{202E}\u{200D}\u{FEFF}\"".utf8),
    ]

    static func inputs(of tree: Json) -> [Json] {
        var found: [Json] = []
        for number in numbers {
            found.append(setting(allNumbersIn: tree, to: number))
        }
        for path in tree.paths() {
            if !path.isEmpty { found.append(tree.removing(at: path)) }
            guard let value = tree.value(at: path) else { continue }
            for other in Pools.wrongValues { found.append(tree.changing(at: path) { _ in other }) }
            switch value {
            case .number:
                for number in numbers { found.append(tree.changing(at: path) { _ in .number(number) }) }
            case .string:
                for text in strings { found.append(tree.changing(at: path) { _ in .raw(text) }) }
            case .array(let items) where !items.isEmpty:
                for number in numbers { found.append(tree.changing(at: path) { _ in .array(items.map { _ in .number(number) }) }) }
            case .object(let members) where !members.isEmpty:
                for number in numbers { found.append(tree.changing(at: path) { _ in .object(members.map { Json.Member(key: $0.key, value: .number(number)) }) }) }
            default: break
            }
        }
        return found
    }

    /// Every `every`th of `inputs`, for a run that cannot afford them all, and always the first ones: the inputs that put all the numbers of the whole tree at the worst at once, which
    /// are what make a sum of huge counts pass an integer. One for `every` is all of them.
    static func sampled(_ inputs: [Json], every: Int) -> [Json] {
        guard every > 1 else { return inputs }
        return inputs.enumerated().filter { $0.offset < numbers.count || $0.offset % every == 0 }.map(\.element)
    }

    private static func setting(allNumbersIn tree: Json, to number: String) -> Json {
        switch tree {
        case .number: return .number(number)
        case .array(let items): return .array(items.map { setting(allNumbersIn: $0, to: number) })
        case .object(let members): return .object(members.map { Json.Member(key: $0.key, value: setting(allNumbersIn: $0.value, to: number)) })
        default: return tree
        }
    }
}
