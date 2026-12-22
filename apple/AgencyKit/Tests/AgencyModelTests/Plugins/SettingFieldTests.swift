@testable import AgencyAPI
@testable import AgencyModel
import Foundation
import Testing

@Suite("The settings of a plugin, typed")
struct SettingFieldTests {
    private func field(_ kind: String, held: SettingValue? = nil, choices: [String] = [], default fallback: String? = nil) throws -> SettingField {
        let choiceText = choices.isEmpty ? "" : #","choices":[\#(choices.map { "\"\($0)\"" }.joined(separator: ","))]"#
        let defaultText = fallback.map { #","default":\#($0)"# } ?? ""
        let spec = try JSONDecoder().decode(SettingSpec.self, from: Data(#"{"name":"s","label":"S","kind":"\#(kind)"\#(choiceText)\#(defaultText)}"#.utf8))
        return try #require(SettingField(spec: spec, held: held))
    }

    private func value(_ kind: String, _ typed: String, choices: [String] = []) throws -> Result<SettingValue?, SettingField.Problem> {
        var made = try field(kind, choices: choices)
        made.entry = typed
        return made.value
    }

    @Test("the spec is read with its choices and its default, and a kind this release does not know has no field")
    func spec() throws {
        let decoded = try JSONDecoder().decode(SettingSpec.self, from: Data(#"{"name":"w","label":"重さ","kind":"choice","choices":["high","all"],"default":"high"}"#.utf8))
        #expect(decoded.choices == ["high", "all"] && decoded.defaultValue == .text("high") && decoded.hasDefault)
        let plain = try JSONDecoder().decode(SettingSpec.self, from: Data(#"{"name":"b","label":"ブランチ","kind":"text"}"#.utf8))
        #expect(plain.choices.isEmpty && plain.defaultValue == nil && !plain.hasDefault)
        let strange = try JSONDecoder().decode(SettingSpec.self, from: Data(#"{"name":"x","label":"X","kind":"colour"}"#.utf8))
        #expect(SettingField(spec: strange, held: nil) == nil)
    }

    @Test("what is held is shown in the form of its kind, and the default stands under an empty field")
    func shown() throws {
        #expect(try field("text", held: .text("main")).entry == "main")
        #expect(try field("integer", held: .integer(7)).entry == "7")
        #expect(try field("lines", held: .lines(["a", "b"])).entry == "a\nb")
        #expect(try field("choice", held: .text("all"), choices: ["high", "all"]).entry == "all")
        #expect(try field("text", held: .integer(7)).entry == "", "a value of another form is not drawn as text")
        let withDefault = try field("text", default: #""main""#)
        #expect(withDefault.entry == "" && withDefault.standing == "main")
        #expect(try field("lines", default: #"["a"]"#).standing == nil)
    }

    @Test("a field left as it was sends what was held, even when it could not be typed back")
    func untouched() throws {
        #expect(try field("integer", held: .integer(1_234_567_890)).value == .success(.integer(1_234_567_890)))
        #expect(try field("url", held: .text("http://example.com")).value == .success(.text("http://example.com")))
        #expect(try field("text", held: .integer(7)).value == .success(.integer(7)))
        #expect(try field("text").value == .success(nil))
    }

    @Test("a text is one line of at most 200 characters with no hidden character; nothing typed is none given")
    func text() throws {
        #expect(try value("text", "  main  ") == .success(.text("main")))
        #expect(try value("text", "") == .success(nil))
        #expect(try value("text", "a\nb") == .failure(.notOneLine))
        #expect(try value("text", "a\u{202E}b") == .failure(.hidden))
        #expect(try value("text", String(repeating: "あ", count: 200)) == .success(.text(String(repeating: "あ", count: 200))))
        #expect(try value("text", String(repeating: "あ", count: 201)) == .failure(.tooLong))
        #expect(try value("text", "１２") == .success(.text("１２")), "a text keeps the digits as they were typed")
    }

    @Test("a URL is https with a host, no user information, no space and at most 2,048 characters")
    func url() throws {
        #expect(try value("url", "https://example.com/hook") == .success(.text("https://example.com/hook")))
        for bad in ["http://example.com", "example.com", "https://", "https:///path", "https://user@example.com", "https://a b.com", "ftp://example.com"] {
            #expect(try value("url", bad) == .failure(.notAURL), "\(bad)")
        }
        #expect(try value("url", "https://example.com/" + String(repeating: "a", count: 2_040)) == .failure(.notAURL))
        #expect(try value("url", "") == .success(nil))
    }

    @Test("an integer is a whole number of at most 9 digits, full-width digits read as plain ones")
    func integer() throws {
        #expect(try value("integer", "42") == .success(.integer(42)))
        #expect(try value("integer", "４２") == .success(.integer(42)))
        #expect(try value("integer", "-3") == .success(.integer(-3)))
        #expect(try value("integer", "999999999") == .success(.integer(999_999_999)))
        for bad in ["1000000000", "1.5", "1e3", "+4", "-", "abc", "1,000"] {
            #expect(try value("integer", bad) == .failure(.notWhole), "\(bad)")
        }
    }

    @Test("lines are at most 50 of at most 200 characters, the blank ones left out")
    func lines() throws {
        #expect(try value("lines", "left-pad\n\n  is-even  \n") == .success(.lines(["left-pad", "is-even"])))
        #expect(try value("lines", " \n ") == .success(nil))
        #expect(try value("lines", (1...50).map(String.init).joined(separator: "\n")) != .failure(.tooManyLines))
        #expect(try value("lines", (1...51).map(String.init).joined(separator: "\n")) == .failure(.tooManyLines))
        #expect(try value("lines", "ok\n" + String(repeating: "x", count: 201)) == .failure(.tooLong))
        #expect(try value("lines", "ok\nb\u{200B}c") == .failure(.hidden))
        var made = try field("lines")
        made.entry = "a\n\nb\n"
        #expect(made.lineCount == 2)
    }

    @Test("a choice is one of the words listed, or none")
    func choice() throws {
        #expect(try value("choice", "all", choices: ["high", "all"]) == .success(.text("all")))
        #expect(try value("choice", "", choices: ["high", "all"]) == .success(nil))
        #expect(try value("choice", "low", choices: ["high", "all"]) == .failure(.notAChoice))
    }
}
