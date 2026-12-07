@testable import AgencyAPI
@testable import AgencyModel
import AgencyProtocol
import Foundation
import Testing

/// The way to fix a key the team does not take (agency#2211): which other devices of the person can add this one again, and the orgs it would come back to through each.
private enum Keys {
    static let own = try! SoftwareP256Signer(rawPrivateKey: Data(repeating: 0x0b, count: 32))
    static let mac = try! SoftwareP256Signer(rawPrivateKey: Data(repeating: 0x0c, count: 32))
    static let ipad = try! SoftwareP256Signer(rawPrivateKey: Data(repeating: 0x0d, count: 32))
    static let browser = try! SoftwareP256Signer(rawPrivateKey: Data(repeating: 0x0e, count: 32))
    static func id(_ signer: SoftwareP256Signer) -> String { signer.publicKey.fingerprint.deviceID }
}

private func device(_ signer: SoftwareP256Signer, _ label: String, custody: String?) -> String {
    let kept = custody.map { #","custody":"\#($0)""# } ?? ""
    return #"{"addedAt":"2026-11-24T12:00:00Z","id":"\#(Keys.id(signer))","label":"\#(label)","publicKey":"\#(signer.publicKey.string)"\#(kept)}"#
}

private func list(_ orgs: [(String, [String])]) -> DeviceList {
    let body = orgs.map { #"{"org":"\#($0.0)","devices":[\#($0.1.joined(separator: ","))]}"# }.joined(separator: ",")
    return try! JSONDecoder().decode(DeviceList.self, from: Data(#"{"orgs":[\#(body)],"requests":[]}"#.utf8))
}

@Suite("The way to fix a key the team does not take")
struct CustodyFixTests {
    private let own = device(Keys.own, "This phone", custody: nil)
    private let mac = device(Keys.mac, "Mac", custody: "hardware")
    private let ipad = device(Keys.ipad, "iPad", custody: "hardware")
    private let browser = device(Keys.browser, "Browser", custody: "browser")

    @Test("only another device that keeps its key in hardware can add this one again: not this one, not a browser's key, not a key said to be in a file or of no known word")
    func onlyHardware() throws {
        let file = device(Keys.browser, "Laptop", custody: "file")
        let unknown = device(Keys.ipad, "Mystery", custody: "somewhere")
        #expect(try #require(CustodyFix(list([("acme", [own, mac, browser])]), ownKey: Keys.own.publicKey.string)).others.map(\.label) == ["Mac"])
        #expect(try #require(CustodyFix(list([("acme", [own, file, unknown, browser])]), ownKey: Keys.own.publicKey.string)).hasOther == false)
        let ownInHardware = device(Keys.own, "This phone", custody: "hardware")
        #expect(try #require(CustodyFix(list([("acme", [ownInHardware])]), ownKey: Keys.own.publicKey.string)).hasOther == false, "this device does not add itself")
    }

    @Test("a device in several orgs is one device, with each org that lists it, in the order the node lists them")
    func oneDeviceManyOrgs() throws {
        let fix = try #require(CustodyFix(list([("acme", [own, mac, ipad]), ("beta", [own, ipad]), ("lab", [mac])]), ownKey: Keys.own.publicKey.string))
        #expect(fix.others.map(\.label) == ["Mac", "iPad"])
        #expect(fix.others.map(\.orgs) == [["acme", "lab"], ["acme", "beta"]])
        #expect(fix.others.map(\.id) == [Keys.id(Keys.mac), Keys.id(Keys.ipad)])
    }

    @Test("this device comes back to the orgs that the device at hand is in, and not to the others, which are named")
    func orgsLeftOut() throws {
        let fix = try #require(CustodyFix(list([("acme", [own, mac]), ("beta", [own, ipad]), ("lab", [own, mac, ipad])]), ownKey: Keys.own.publicKey.string))
        let macOnly = try #require(fix.others.first { $0.label == "Mac" })
        #expect(fix.returnsTo(by: macOnly) == ["acme", "lab"] && fix.leftOut(by: macOnly) == ["beta"])
        let ipadOnly = try #require(fix.others.first { $0.label == "iPad" })
        #expect(fix.returnsTo(by: ipadOnly) == ["beta", "lab"] && fix.leftOut(by: ipadOnly) == ["acme"])
    }

    @Test("a device that is in every org of this one leaves none out")
    func noneLeftOut() throws {
        let fix = try #require(CustodyFix(list([("acme", [own, mac]), ("beta", [own, mac])]), ownKey: Keys.own.publicKey.string))
        #expect(fix.leftOut(by: fix.others[0]).isEmpty && fix.returnsTo(by: fix.others[0]) == ["acme", "beta"])
    }

    @Test("a list that does not hold this device has nothing to fix")
    func notInTheList() {
        #expect(CustodyFix(list([("acme", [mac])]), ownKey: Keys.own.publicKey.string) == nil)
        #expect(CustodyFix(list([]), ownKey: Keys.own.publicKey.string) == nil)
    }

    @Test("with no other device that keeps its key in hardware there is none to add this one again, and nothing offers to remove it")
    func noneRegistered() throws {
        let fix = try #require(CustodyFix(list([("acme", [own, browser])]), ownKey: Keys.own.publicKey.string))
        #expect(!fix.hasOther && fix.others.isEmpty)
    }
}

private final class OneList: DevicesSource, @unchecked Sendable {
    private let lock = NSLock()
    private var answer: Result<DeviceList, Error>
    init(_ answer: Result<DeviceList, Error>) { self.answer = answer }
    func set(_ answer: Result<DeviceList, Error>) { lock.withLock { self.answer = answer } }
    func devices() async throws -> DeviceList { try lock.withLock { try answer.get() } }
    func heldChanges() async throws -> [RootChangeRef] { [] }
    func about() async throws -> About { About(capabilities: []) }
}

private struct NoAdd: DeviceApprover {
    func approve(_ request: DeviceRequest, shown: DeviceFacts.AddPlan) async throws -> [DeviceChangeResult] { throw NodeError.notSignedIn }
}

@MainActor
@Suite("The devices store's way to fix a key the team does not take")
struct CustodyFixStoreTests {
    private let own = device(Keys.own, "This phone", custody: nil)
    private let mac = device(Keys.mac, "Mac", custody: "hardware")

    @Test("there is none until the node's list has been read, and it is from the list as last read")
    func fromTheListAsRead() async throws {
        let source = OneList(.success(list([("acme", [own, mac])])))
        let store = DevicesStore(source: source, adder: NoAdd(), ownKey: Keys.own.publicKey)
        #expect(store.custodyFix == nil)
        await store.refresh()
        #expect(try #require(store.custodyFix).others.map(\.label) == ["Mac"])
        source.set(.success(list([("acme", [own])])))
        await store.refresh()
        #expect(try #require(store.custodyFix).hasOther == false, "the list as last read is the one it is worked out from")
    }

    @Test("a list that could not be read leaves none, and says why")
    func unread() async {
        let store = DevicesStore(source: OneList(.failure(NodeError.http(status: 502, message: "down"))), adder: NoAdd(), ownKey: Keys.own.publicKey)
        await store.refresh()
        #expect(store.custodyFix == nil && store.loadFailure != nil)
    }
}
