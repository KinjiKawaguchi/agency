import Foundation
import Testing

/// The line the system shows when the app asks for Face ID says what it is for, in the glossary's words and in both languages (agency#4706). The strings are in the project and in the app's
/// resource files, which no test compiles, so they are read.
@Suite("The Face ID purpose")
struct FaceIDPurposeGuardTests {
    private static func read(_ path: String) throws -> String {
        var url = URL(fileURLWithPath: #filePath)
        for _ in 0..<4 { url.deleteLastPathComponent() }
        return try String(contentsOf: url.appendingPathComponent(path), encoding: .utf8)
    }

    @Test("the project, the Japanese and the English strings say what Face ID is for, and no word of the glossary's Do-not-use list is in them")
    func purpose() throws {
        let project = try Self.read("project.yml")
        let japanese = try Self.read("Shared/ja.lproj/InfoPlist.strings")
        let english = try Self.read("Shared/en.lproj/InfoPlist.strings")
        #expect(project.components(separatedBy: "NSFaceIDUsageDescription:").count == 2, "the iPhone's, once")
        let line = try #require(project.split(separator: "\n").first { $0.contains("NSFaceIDUsageDescription:") }).description
        for part in ["リクエストの決定", "コメント", "メッセージの送信", "署名に使うブラウザとアプリの追加・名前の変更・取り外し", "Face ID"] {
            #expect(line.contains(part), Comment(rawValue: "the project's line does not say \(part)"))
            #expect(part == "Face ID" || japanese.contains(part), Comment(rawValue: "the Japanese strings do not say \(part)"))
        }
        #expect(japanese.contains("\"NSFaceIDUsageDescription\" = \"" + line.replacingOccurrences(of: "        NSFaceIDUsageDescription: ", with: "") + "\";"), "the Japanese strings are the project's line")
        #expect(english.contains("\"NSFaceIDUsageDescription\" = \"Face ID confirms that it is you when you decide a request, send a comment or a message, or add, rename or remove a device that signs.\";"))
        for words in ["決裁", "端末", "デバイス"] {
            #expect(!line.contains(words) && !japanese.contains(words), Comment(rawValue: "\(words) is in the glossary's Do-not-use list"))
        }
    }
}
