@testable import AgencyModel
import Testing

@Suite("Key protection wording")
struct KeyProtectionWordingTests {
    @Test("a key made to take Face ID alone says Face ID, in the words the screens always used")
    func faceIDAlone() {
        let protection = KeyProtection.faceID
        #expect(Ja.Key.confirmSend(protection) == "送るときに Face ID で確認します。")
        #expect(Ja.Key.confirmAdd(protection) == "登録するときに Face ID で確認します。")
        #expect(Ja.Key.resetExplain(protection) == "Face ID の登録を変えたあとで署名できなくなったときに使います。作り直すと、このアプリをもう一度登録する必要があります。")
        #expect(Ja.Key.noKey(protection) == "このアプリでは、決定に署名する鍵を作れません。Face ID を設定してから、アプリを開き直してください。")
        #expect(Ja.Key.symbol(protection) == "faceid")
    }

    @Test("a key made to take Touch ID alone says Touch ID")
    func touchIDAlone() {
        let protection = KeyProtection.touchID
        #expect(Ja.Key.confirmSend(protection) == "送るときに Touch ID で確認します。")
        #expect(Ja.Key.resetExplain(protection).hasPrefix("Touch ID の登録を変えたあとで"))
        #expect(Ja.Key.noKey(protection).contains("Touch ID を設定してから"))
        #expect(Ja.Key.symbol(protection) == "touchid")
    }

    @Test("a key that takes the passcode says Face ID or the passcode, and a change of faces does not break it")
    func faceIDOrPasscode() {
        let protection = KeyProtection.faceIDOrPasscode
        #expect(Ja.Key.confirmSend(protection) == "送るときに Face ID かパスコードで確認します。")
        #expect(Ja.Key.confirmAdd(protection) == "登録するときに Face ID かパスコードで確認します。")
        #expect(Ja.Key.resetExplain(protection) == "鍵を使えなくなったときに使います。作り直すと、このアプリをもう一度登録する必要があります。")
        #expect(Ja.Key.noKey(protection) == "このアプリでは、決定に署名する鍵を作れません。パスコードを設定してから、アプリを開き直してください。")
        #expect(Ja.InboxItem.confirmHint(protection).hasPrefix("Face ID かパスコードで署名してから、"), "the confirmation before a decision names both")
        #expect(Ja.Key.symbol(protection) == "faceid")
    }

    @Test("a Touch ID iPhone or iPad says Touch ID and the passcode, and an iPad with no biometry says the passcode")
    func touchIDOrPasscodeAndNone() {
        #expect(Ja.Key.confirmSend(.touchIDOrPasscode) == "送るときに Touch ID かパスコードで確認します。")
        #expect(Ja.Key.confirmAdd(.touchIDOrPasscode) == "登録するときに Touch ID かパスコードで確認します。")
        #expect(Ja.Key.symbol(.touchIDOrPasscode) == "touchid")
        #expect(Ja.Key.confirmSend(.passcode) == "送るときに パスコードで確認します。")
        #expect(Ja.Key.symbol(.passcode) == "lock")
    }

    @Test("no word of a device that has no Face ID says Face ID")
    func faceIDOnlyWhereThereIsFaceID() {
        for protection in [KeyProtection.touchID, .touchIDOrPasscode, .passcode, .touchIDOrPassword] {
            let words = [
                Ja.Key.confirmSend(protection), Ja.Key.confirmAdd(protection), Ja.Key.resetExplain(protection), Ja.Key.noKey(protection),
                Ja.Key.symbol(protection), Ja.InboxItem.confirmHint(protection),
            ]
            #expect(words.allSatisfy { !$0.contains("Face ID") && $0 != "faceid" }, "\(protection)")
        }
        #expect(!Ja.Key.Unusable.explain.contains("Face ID"), "the sentence for a key that cannot be used names no biometry of a device")
    }

    @Test("the sentence of a key that cannot be used does not say the passcode was removed: that path is a key that is gone")
    func unusableIsNotGone() {
        #expect(!Ja.Key.Unusable.explain.contains("パスコードを消した"))
        #expect(!Ja.Key.Unusable.cannotDecide.contains("パスコードを消した"))
    }

    @Test("a key that is gone says so, names the key the node still lists, and says what comes of a new key")
    func gone() {
        let text = Ja.Key.Gone.explain(previousCode: "a652-124a-fda7")
        #expect(text.contains("a652-124a-fda7") && text.contains("パスコードを消した") && text.contains("自動では作りません"))
        #expect(Ja.Key.Gone.makeExplain.contains("前の鍵の登録を解除してください"))
        #expect(Ja.Key.Gone.cannotDecide.contains("決定はできません") && Ja.Key.Gone.cannotDecide.contains("読むことはできます"))
    }

    @Test("the devices screen says that whoever knows the passcode signs decisions and device changes, and what to do with a lost device")
    func lostDevice() {
        let text = Ja.Devices.ifLost
        #expect(text.contains("パスコードを知っている人"))
        #expect(text.contains("決定にも") && text.contains("登録と登録解除にも署名できます"))
        #expect(text.contains("なくしたとき") && text.contains("すぐに登録を解除して") && text.contains("そのあとに登録された"))
    }

    @Test("the Mac says Touch ID or the Mac's password, and calls itself a Mac")
    func mac() {
        let protection = KeyProtection.touchIDOrPassword
        #expect(Ja.Key.confirmSend(protection) == "送るときに Touch ID か Mac のパスワードで確認します。")
        #expect(Ja.Key.confirmAdd(protection) == "登録するときに Touch ID か Mac のパスワードで確認します。")
        #expect(Ja.Key.resetExplain(protection) == "鍵を使えなくなったときに使います。作り直すと、この Mac をもう一度登録する必要があります。")
        #expect(!Ja.Key.resetExplain(protection).contains("の登録を変えた"), "with the password as an alternative, a change of fingerprints does not break the key")
        #expect(Ja.Key.noKey(protection).hasPrefix("この Mac では"))
        #expect(Ja.Key.symbol(protection) == "touchid")
    }
}
