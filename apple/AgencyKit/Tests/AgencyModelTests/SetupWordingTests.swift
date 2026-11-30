import AgencyKit
@testable import AgencyModel
import Foundation
import Testing

/// The first screen and the prompt before the system's own ask for notifications are in Japanese, like the rest of the app (agency#1102).
@Suite("The start-up screen and the notification prompt are in Japanese")
struct SetupWordingTests {
    /// Whether the text holds a Japanese letter (hiragana, katakana or a kanji).
    private func hasJapanese(_ text: String) -> Bool {
        text.unicodeScalars.contains { (0x3040...0x30FF).contains($0.value) || (0x4E00...0x9FFF).contains($0.value) }
    }

    @Test("each reason an address is not taken is said in words for the person who typed it, and the validation gives each of them")
    func problems() {
        #expect(Ja.Setup.problem(.empty) == "ホームノードのアドレスを入力してください。")
        #expect(Ja.Setup.problem(.invalid) == "このアドレスは正しくありません。")
        #expect(Ja.Setup.problem(.unsupportedScheme) == "https のアドレスを入力してください。")
        #expect(Ja.Setup.problem(.hasCredentials) == "アドレスには、ユーザー名やパスワードを含めないでください。")
        #expect(Ja.Setup.problem(.insecureRemoteHost) == "https を使ってください。http が使えるのは、このマシンと .local の名前だけです。")
        for input in ["", "   ", "ftp://node.example.com", "https://alice:secret@node.example.com", "http://node.example.com", "not an address"] {
            do {
                _ = try HomeNodeURL(validating: input)
                Issue.record("\(input) was taken")
            } catch let error as HomeNodeURLError {
                #expect(hasJapanese(Ja.Setup.problem(error)), Comment(rawValue: "\(input): \(error) has Japanese words"))
            } catch {
                Issue.record("\(input) gave \(error)")
            }
        }
    }

    @Test("the screen's own words are Japanese, and the example address is an address and not a sentence")
    func screen() {
        #expect(Ja.Setup.prompt == "ホームノードのアドレスを入力してください。次の画面でサインインします。")
        #expect(Ja.Setup.connect == "接続する")
        #expect(!hasJapanese(Ja.Setup.example) && !Ja.Setup.example.contains(" "))
    }

    @Test("the prompt before the system's ask names what the notices are for, and its two answers")
    func prompt() {
        #expect(Ja.PushPrompt.title == "通知を受け取りますか？")
        #expect(Ja.PushPrompt.message == "あなた宛てのリクエストが届いたときに、Agency が通知できます。")
        #expect(Ja.PushPrompt.turnOn == "オンにする" && Ja.PushPrompt.notNow == "あとで")
    }
}
