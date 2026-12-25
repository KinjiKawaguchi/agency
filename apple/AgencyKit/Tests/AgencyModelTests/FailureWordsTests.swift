import AgencyAPI
import AgencyProtocol
@testable import AgencyModel
import Foundation
import Testing

/// The reasons the app writes for a failure are in Japanese, as the sentences they sit in are (agency#1130). The node's own messages stay as the node wrote them.
@MainActor
@Suite("The reasons of a failure are in Japanese")
struct FailureWordsTests {
    private func hasJapanese(_ text: String) -> Bool {
        text.unicodeScalars.contains { (0x3040...0x30FF).contains($0.value) || (0x4E00...0x9FFF).contains($0.value) }
    }

    @Test("each failure of a read or a reply the app words itself has its Japanese words")
    func reasons() {
        #expect(DeskStore.reason(NodeError.notSignedIn) == "サインインしていません。")
        #expect(DeskStore.reason(NodeError.sessionExpired) == Ja.Desk.signInEnded)
        #expect(DeskStore.reason(NodeError.unreadable("not json")) == "ノードの答えを読み取れませんでした。")
        #expect(DeskStore.reason(EnvelopeError.unknownKind) == Ja.Paper.cannotAnswerHere)
    }

    @Test("the client's own sentence for a conversation it never asked the node for is said in Japanese, and the node's own words are still its own")
    func noSuchConversation() {
        #expect(DeskStore.reason(NodeError.http(status: 404, message: NodeClient.noSuchConversationMessage)) == "このチャットはありません。")
        #expect(DeskStore.reason(NodeError.http(status: 404, message: "no such team")) == "no such team", "a message of the node passes through")
        #expect(DeskStore.reason(NodeError.http(status: 404, message: nil)) == "HTTP 404")
    }

    @Test("a key that was stored and is then gone says so in Japanese, as the reason on the card of a key that cannot be used")
    func keyWentMissing() {
        #expect(Ja.Failure.keyWentMissing == "このアプリの署名の鍵が、見つかりませんでした。")
        #expect(hasJapanese(Ja.Failure.keychainError) && Ja.Failure.noSuchConversation == "このチャットはありません。")
    }

    @Test("a reply that could not be made is said in words, for every reason there is, and never as the name of a case")
    func replyReasons() {
        let all: [DeskReplyError] = [.notYours, .unknownOption("zzz"), .optionsNeedAChoiceOrAComment, .textRequired, .noOptionsToChoose, .cannotAnswerHere]
        for error in all {
            let words = DeskStore.reason(error)
            #expect(words == Ja.Failure.reply(error) && hasJapanese(words), Comment(rawValue: "\(error)"))
            #expect(!words.contains("zzz") && !words.contains("("), "no case name or value of the error reaches the screen")
        }
        #expect(Ja.Failure.reply(.textRequired) == "文章を入力してください。")
    }

    @Test("the node's own words and the status are passed through as they are")
    func nodesOwnWords() {
        #expect(DeskStore.reason(NodeError.http(status: 403, message: "only the owner of this team sets a priority")) == "only the owner of this team sets a priority")
        #expect(DeskStore.reason(NodeError.http(status: 502, message: nil)) == "HTTP 502")
    }

    @Test("a key that could not be made says why in Japanese, and with no reason from the system says so")
    func keyReasons() {
        #expect(Ja.Failure.noSecureEnclave == "この機種には Secure Enclave がありません。")
        #expect(Ja.Failure.keyProtectionNotSet("Face ID is off") == "鍵の保護を設定できませんでした: Face ID is off")
        #expect(hasJapanese(Ja.Failure.unknownReason))
    }
}
