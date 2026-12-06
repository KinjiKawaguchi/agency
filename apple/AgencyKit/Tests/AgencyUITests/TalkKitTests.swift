#if canImport(SwiftUI)
import AgencyAPI
import AgencyModel
import AgencyProtocol
import Foundation
import Testing
@testable import AgencyUI

@MainActor
@Suite("TalkKit")
struct TalkKitTests {
    private struct NoList: TalkSource {
        func me() async throws -> Me {
            try JSONDecoder().decode(Me.self, from: Data(#"{"account":{"fingerprint":"x","id":"alice","label":"Alice"},"funding":[],"orgs":[]}"#.utf8))
        }
        func about() async throws -> About { About(capabilities: []) }
        func conversations() async throws -> ConversationList { ConversationList(agents: [], unavailable: []) }
        func markConversationRead(org: String, team: String, talkWith: String, through entry: String) async throws -> ReadMarked { throw NodeError.http(status: 404, message: nil) }
    }

    private struct Nobody: MessageSubmitter {
        func submit(_ message: SignedMessage, org: String, team: String) async throws -> MessageResult { throw NodeError.unreadable("offline") }
    }

    private let key = try! SoftwareP256Signer(rawPrivateKey: Data(repeating: 0x0b, count: 32)).publicKey

    private func kit(_ claim: DeviceKeyCustody?) -> TalkKit {
        TalkKit(
            store: TalkStore(source: NoList(), retry: .never), outbox: MessageOutbox(storage: MemoryMessageStorage(), submitter: Nobody()),
            deviceCustody: claim
        ) { _ in fatalError("no conversation is made here") }
    }

    @Test("the kit says the word of the claim it is given, and none without a key")
    func saysTheClaimsWord() {
        #expect(kit(.claiming(.hardware, of: key)).deviceCustody == .hardware)
        #expect(kit(.file).deviceCustody == .file)
        #expect(kit(.browser).deviceCustody == .browser)
        #expect(kit(nil).deviceCustody == nil)
    }
}
#endif
