import Foundation

/// A JSON value that keeps what a decoder must be able to meet and that Swift's own types cannot hold: a number as the text it was written in (1e999, 18446744073709551616),
/// and `raw` bytes put in as they are (a lone surrogate escape, bytes that are not UTF-8, a hundred thousand brackets, text that is not JSON at all).
indirect enum Json: Sendable {
    case null
    case bool(Bool)
    case number(String)
    case string(String)
    case array([Json])
    case object([Member])
    case raw([UInt8])

    struct Member: Sendable {
        var key: String
        var value: Json
    }

    /// The bytes of the value, written without spaces.
    func bytes() -> [UInt8] {
        var out: [UInt8] = []
        write(into: &out)
        return out
    }

    private func write(into out: inout [UInt8]) {
        switch self {
        case .null: out += Array("null".utf8)
        case .bool(let flag): out += Array((flag ? "true" : "false").utf8)
        case .number(let text): out += Array(text.utf8)
        case .string(let text): Self.writeString(text, into: &out)
        case .raw(let bytes): out += bytes
        case .array(let items):
            out.append(UInt8(ascii: "["))
            for (index, item) in items.enumerated() {
                if index > 0 { out.append(UInt8(ascii: ",")) }
                item.write(into: &out)
            }
            out.append(UInt8(ascii: "]"))
        case .object(let members):
            out.append(UInt8(ascii: "{"))
            for (index, member) in members.enumerated() {
                if index > 0 { out.append(UInt8(ascii: ",")) }
                Self.writeString(member.key, into: &out)
                out.append(UInt8(ascii: ":"))
                member.value.write(into: &out)
            }
            out.append(UInt8(ascii: "}"))
        }
    }

    private static func writeString(_ text: String, into out: inout [UInt8]) {
        out.append(UInt8(ascii: "\""))
        for scalar in text.unicodeScalars {
            switch scalar {
            case "\"": out += Array("\\\"".utf8)
            case "\\": out += Array("\\\\".utf8)
            case "\n": out += Array("\\n".utf8)
            default:
                if scalar.value < 0x20 {
                    out += Array(String(format: "\\u%04x", scalar.value).utf8)
                } else {
                    out += Array(String(scalar).utf8)
                }
            }
        }
        out.append(UInt8(ascii: "\""))
    }
}

// MARK: - Reading a fixture

extension Json {
    /// A fixture's value. A fixture is valid JSON the repository wrote, so anything else is a mistake of the test.
    static func parse(_ data: Data) throws -> Json {
        var reader = Reader(bytes: Array(data))
        let value = try reader.value()
        reader.skipSpace()
        guard reader.position == reader.bytes.count else { throw ReadError.trailing(reader.position) }
        return value
    }

    enum ReadError: Error {
        case trailing(Int)
        case unexpected(Int)
    }

    private struct Reader {
        let bytes: [UInt8]
        var position = 0

        mutating func skipSpace() {
            while position < bytes.count, [0x20, 0x0A, 0x0D, 0x09].contains(bytes[position]) { position += 1 }
        }

        mutating func value() throws -> Json {
            skipSpace()
            guard position < bytes.count else { throw ReadError.unexpected(position) }
            switch bytes[position] {
            case UInt8(ascii: "{"): return try object()
            case UInt8(ascii: "["): return try array()
            case UInt8(ascii: "\""): return .string(try string())
            case UInt8(ascii: "t"): try word("true"); return .bool(true)
            case UInt8(ascii: "f"): try word("false"); return .bool(false)
            case UInt8(ascii: "n"): try word("null"); return .null
            default: return try number()
            }
        }

        mutating func word(_ text: String) throws {
            let expected = Array(text.utf8)
            guard bytes.count - position >= expected.count, Array(bytes[position..<position + expected.count]) == expected else { throw ReadError.unexpected(position) }
            position += expected.count
        }

        mutating func number() throws -> Json {
            let start = position
            while position < bytes.count, "+-0123456789.eE".utf8.contains(bytes[position]) { position += 1 }
            guard position > start else { throw ReadError.unexpected(position) }
            return .number(String(decoding: bytes[start..<position], as: UTF8.self))
        }

        mutating func string() throws -> String {
            position += 1
            var raw: [UInt8] = []
            while position < bytes.count, bytes[position] != UInt8(ascii: "\"") {
                if bytes[position] == UInt8(ascii: "\\") {
                    position += 1
                    guard position < bytes.count else { throw ReadError.unexpected(position) }
                    let escaped = bytes[position]
                    position += 1
                    switch escaped {
                    case UInt8(ascii: "n"): raw.append(0x0A)
                    case UInt8(ascii: "t"): raw.append(0x09)
                    case UInt8(ascii: "r"): raw.append(0x0D)
                    case UInt8(ascii: "b"): raw.append(0x08)
                    case UInt8(ascii: "f"): raw.append(0x0C)
                    case UInt8(ascii: "u"):
                        guard bytes.count - position >= 4, let code = UInt32(String(decoding: bytes[position..<position + 4], as: UTF8.self), radix: 16) else { throw ReadError.unexpected(position) }
                        position += 4
                        var scalar = code
                        if (0xD800...0xDBFF).contains(code), bytes.count - position >= 6, bytes[position] == UInt8(ascii: "\\"), bytes[position + 1] == UInt8(ascii: "u"),
                           let low = UInt32(String(decoding: bytes[position + 2..<position + 6], as: UTF8.self), radix: 16), (0xDC00...0xDFFF).contains(low) {
                            position += 6
                            scalar = 0x10000 + ((code - 0xD800) << 10) + (low - 0xDC00)
                        }
                        raw += Array(String(Unicode.Scalar(scalar).map(Character.init) ?? "\u{FFFD}").utf8)
                    default: raw.append(escaped)
                    }
                } else {
                    raw.append(bytes[position])
                    position += 1
                }
            }
            guard position < bytes.count else { throw ReadError.unexpected(position) }
            position += 1
            return String(decoding: raw, as: UTF8.self)
        }

        mutating func array() throws -> Json {
            position += 1
            var items: [Json] = []
            skipSpace()
            if position < bytes.count, bytes[position] == UInt8(ascii: "]") { position += 1; return .array(items) }
            while true {
                items.append(try value())
                skipSpace()
                guard position < bytes.count else { throw ReadError.unexpected(position) }
                let next = bytes[position]
                position += 1
                if next == UInt8(ascii: "]") { return .array(items) }
                guard next == UInt8(ascii: ",") else { throw ReadError.unexpected(position) }
            }
        }

        mutating func object() throws -> Json {
            position += 1
            var members: [Member] = []
            skipSpace()
            if position < bytes.count, bytes[position] == UInt8(ascii: "}") { position += 1; return .object(members) }
            while true {
                skipSpace()
                guard position < bytes.count, bytes[position] == UInt8(ascii: "\"") else { throw ReadError.unexpected(position) }
                let key = try string()
                skipSpace()
                guard position < bytes.count, bytes[position] == UInt8(ascii: ":") else { throw ReadError.unexpected(position) }
                position += 1
                members.append(Member(key: key, value: try value()))
                skipSpace()
                guard position < bytes.count else { throw ReadError.unexpected(position) }
                let next = bytes[position]
                position += 1
                if next == UInt8(ascii: "}") { return .object(members) }
                guard next == UInt8(ascii: ",") else { throw ReadError.unexpected(position) }
            }
        }
    }
}
