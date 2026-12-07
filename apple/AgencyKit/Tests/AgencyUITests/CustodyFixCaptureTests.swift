#if canImport(SwiftUI) && os(macOS)
@testable import AgencyAPI
@testable import AgencyModel
import AgencyProtocol
import SwiftUI
import Testing
@testable import AgencyUI

/// What 直し方 opens for a key the team does not take (agency#2211), drawn from made-up devices, offscreen and never in an app: the question with one device and with several, the
/// two cases that never offer removal, and the steps, with an org it does not come back to. With `AGENCY_SNAPSHOT_DIR` set each leaves a PNG to look at.
@MainActor
@Suite("The way to fix a key the team does not take, rendered", .serialized)
struct CustodyFixCaptureTests {
    private enum Keys {
        static let own = try! SoftwareP256Signer(rawPrivateKey: Data(repeating: 0x0b, count: 32))
        static let mac = try! SoftwareP256Signer(rawPrivateKey: Data(repeating: 0x0c, count: 32))
        static let ipad = try! SoftwareP256Signer(rawPrivateKey: Data(repeating: 0x0d, count: 32))
        static let browser = try! SoftwareP256Signer(rawPrivateKey: Data(repeating: 0x0e, count: 32))
    }

    private struct Source: DevicesSource {
        let list: DeviceList
        func devices() async throws -> DeviceList { list }
        func heldChanges() async throws -> [RootChangeRef] { [] }
        func about() async throws -> About { About(capabilities: []) }
    }

    private struct NoAdd: DeviceApprover {
        func approve(_ request: DeviceRequest, shown: DeviceFacts.AddPlan) async throws -> [DeviceChangeResult] { throw NodeError.notSignedIn }
    }

    private static func device(_ signer: SoftwareP256Signer, _ label: String, custody: String?) -> String {
        let kept = custody.map { #","custody":"\#($0)""# } ?? ""
        return #"{"addedAt":"2026-11-24T12:00:00Z","id":"\#(signer.publicKey.fingerprint.deviceID)","label":"\#(label)","publicKey":"\#(signer.publicKey.string)"\#(kept)}"#
    }

    private static let own = device(Keys.own, "iPhone of Alice", custody: nil)
    private static let mac = device(Keys.mac, "Mac of Alice", custody: "hardware")
    private static let ipad = device(Keys.ipad, "iPad of Alice", custody: "hardware")
    private static let browser = device(Keys.browser, "Browser of Alice", custody: "browser")

    private func store(_ orgs: [(String, [String])]) async -> DevicesStore {
        let body = orgs.map { #"{"org":"\#($0.0)","devices":[\#($0.1.joined(separator: ","))]}"# }.joined(separator: ",")
        let list = try! JSONDecoder().decode(DeviceList.self, from: Data(#"{"orgs":[\#(body)],"requests":[]}"#.utf8))
        let store = DevicesStore(source: Source(list: list), adder: NoAdd(), ownKey: Keys.own.publicKey)
        await store.refresh()
        return store
    }

    private func capture(_ name: String, _ store: DevicesStore, answer: CustodyFixAnswer = .asking) {
        for scheme in [ColorScheme.light, .dark] {
            let panel = CustodyFixPanel(store: store, device: "この iPhone", onOpenList: {}, answer: answer, onClose: {}).padding(Theme.gutter)
            let phone = Snapshot.capture("fix-\(name)", panel, scheme: scheme)
            #expect(!phone.png.isEmpty && phone.size.width == Snapshot.phoneWidth, "\(name) fits a phone")
        }
    }

    @Test("the question with one device that can add it again, and with two")
    func asking() async {
        capture("one", await store([("acme", [Self.own, Self.mac, Self.browser])]))
        capture("several", await store([("acme", [Self.own, Self.mac, Self.ipad])]))
    }

    @Test("not now: the answer is that none is at hand, and there is none")
    func notNow() async {
        let one = await store([("acme", [Self.own, Self.mac])])
        #expect(one.custodyFix?.others.count == 1)
        capture("not-at-hand", one, answer: .notAtHand)
        let none = await store([("acme", [Self.own, Self.browser])])
        #expect(none.custodyFix?.hasOther == false)
        capture("none", none)
    }

    @Test("the steps, naming the orgs it comes back to and the ones it does not")
    func steps() async throws {
        let many = await store([("acme", [Self.own, Self.mac]), ("beta", [Self.own, Self.ipad])])
        let fix = try #require(many.custodyFix)
        let mac = try #require(fix.others.first { $0.label == "Mac of Alice" })
        #expect(fix.leftOut(by: mac) == ["beta"])
        capture("steps", many, answer: .atHand(mac.id))
        let all = await store([("acme", [Self.own, Self.mac])])
        capture("steps-all", all, answer: .atHand(try #require(all.custodyFix?.others.first).id))
    }
}
#endif
