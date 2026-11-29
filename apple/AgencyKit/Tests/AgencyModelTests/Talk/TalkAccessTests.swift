import AgencyAPI
@testable import AgencyModel
import AgencyProtocol
import Foundation
import Testing

@Suite("Whether this device may write to an agent")
struct TalkAccessTests {
    private func agent(takes custody: String) throws -> TalkableAgent {
        let json = #"{"org":"acme","team":"app","teamLabel":"App","talkWith":"lead","label":"Lead","isAwaitingReply":false,"takesCustody":\#(custody)}"#
        return try JSONDecoder().decode(TalkableAgent.self, from: Data(json.utf8))
    }

    @Test("a node that takes this device's custody is written to; one that names none is off; one that names others is not for this device")
    func access() throws {
        #expect(TalkAccess(try agent(takes: #"["hardware","browser"]"#), deviceCustody: .hardware) == .allowed)
        #expect(TalkAccess(try agent(takes: "[]"), deviceCustody: .hardware) == .off)
        #expect(TalkAccess(try agent(takes: #"["browser"]"#), deviceCustody: .hardware) == .notFromThisDevice)
        #expect(TalkAccess(try agent(takes: #"["quantum"]"#), deviceCustody: .hardware) == .off, "a custody this app does not know is left out, and none is left")
    }

    @Test("only a custody that is not allowed has words, and they say why")
    func words() throws {
        #expect(TalkAccess.allowed.words == nil)
        #expect(TalkAccess.off.words == Ja.Talk.Composer.off && TalkAccess.notFromThisDevice.words == Ja.Talk.Composer.notFromThisDevice)
        #expect(TalkAccess.noKey.words == Ja.Talk.Composer.noKey)
        #expect(Set([TalkAccess.off.words, TalkAccess.notFromThisDevice.words, TalkAccess.noKey.words]).count == 3)
    }

    @Test("the problems of the words are told, and the others are not the owner's to fix")
    func composerWords() {
        #expect(MessageError.hiddenCharacter.composerWords == Ja.Talk.Composer.hidden)
        #expect(MessageError.textTooLong.composerWords == Ja.Talk.Composer.tooLong)
        #expect(MessageError.empty.composerWords == nil && MessageError.notTrimmed.composerWords == nil)
    }
}
