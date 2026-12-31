@testable import AgencyAPI
@testable import AgencyModel
import Foundation
import Testing

private final class MemoryStorage: NotificationPreferencesStorage, @unchecked Sendable {
    private let lock = NSLock()
    private var kept: NotificationPreferences?
    private var saves = 0

    init(_ kept: NotificationPreferences? = nil) { self.kept = kept }
    func load() -> NotificationPreferences? { lock.withLock { kept } }
    func save(_ preferences: NotificationPreferences) { lock.withLock { kept = preferences; saves += 1 } }
    var saveCount: Int { lock.withLock { saves } }
}

@Suite("NotificationPreferences")
struct NotificationPreferencesTests {
    @Test("every kind starts on, and the push kinds are named as the node names them, in a fixed order")
    func standard() {
        #expect(NotificationPreferences.standard.bannerKinds == Set(EventKind.allCases))
        #expect(NotificationPreferences.standard.pushEventNames == ["request", "device", "decision", "reply", "teamNode", "unit", "rule"])
        #expect(NotificationPreferences(bannerKinds: [], pushKinds: [.decision, .request]).pushEventNames == ["request", "decision"])
        #expect(NotificationPreferences(bannerKinds: [], pushKinds: []).pushEventNames == [])
    }

    @Test("a push kind is the push for the kind of news of the same name, and a reply, a team's node, an agent's change of a unit and a broken rule have no banner of their own yet")
    func eventKinds() {
        let withBanner = PushKind.allCases.filter { $0 != .reply && $0 != .teamNode && $0 != .unit && $0 != .rule }
        #expect(withBanner.map { $0.eventKind?.name } == withBanner.map(\.rawValue))
        #expect(PushKind.reply.eventKind == nil && PushKind.teamNode.eventKind == nil && PushKind.unit.eventKind == nil
                && PushKind.rule.eventKind == nil)
    }

    @Test("a reply is registered only toward a node that lists agentMessages, and the other kinds always")
    func repliesOnlyWhereTheNodeSendsThem() {
        let all = NotificationPreferences.standard
        #expect(all.pushEventNames(offeredBy: About(capabilities: ["agentMessages"])) == ["request", "device", "decision", "reply"])
        #expect(all.pushEventNames(offeredBy: About(capabilities: ["pushDevice"])) == ["request", "device", "decision"])
        #expect(all.pushEventNames(offeredBy: nil) == ["request", "device", "decision"], "a node that has not said is not sent a kind it may refuse")
        #expect(NotificationPreferences(bannerKinds: [], pushKinds: [.reply]).pushEventNames(offeredBy: About(capabilities: [])) == [])
        #expect(NotificationPreferences(bannerKinds: [], pushKinds: [.request]).pushEventNames(offeredBy: About(capabilities: ["agentMessages"])) == ["request"], "one the owner turned off is not asked for")
        #expect(PushKind.offered(by: About(capabilities: ["agentMessages", "teamNodeNotices", "unitNotices", "ruleActions"])) == PushKind.allCases)
        #expect(PushKind.offered(by: nil) == [.request, .device, .decision])
        #expect(About.Capability.agentMessages.rawValue == "agentMessages")
        #expect(Ja.NotificationSettings.title(of: PushKind.reply) == "エージェントが返信したとき")
    }

    @Test("a team's node is registered only toward a node that lists teamNodeNotices, whatever else it lists, and never toward one that has not said")
    func teamNodesOnlyWhereTheNodeSendsThem() {
        let all = NotificationPreferences.standard
        #expect(all.pushEventNames(offeredBy: About(capabilities: ["teamNodeNotices"])) == ["request", "device", "decision", "teamNode"])
        #expect(all.pushEventNames(offeredBy: About(capabilities: ["agentMessages", "teamNodeNotices"])) == ["request", "device", "decision", "reply", "teamNode"])
        #expect(all.pushEventNames(offeredBy: About(capabilities: ["agentMessages"])) == ["request", "device", "decision", "reply"])
        #expect(all.pushEventNames(offeredBy: nil) == ["request", "device", "decision"])
        #expect(NotificationPreferences(bannerKinds: [], pushKinds: [.teamNode]).pushEventNames(offeredBy: About(capabilities: [])) == [])
        #expect(NotificationPreferences(bannerKinds: [], pushKinds: [.request]).pushEventNames(offeredBy: About(capabilities: ["teamNodeNotices"])) == ["request"], "one the owner turned off is not asked for")
        #expect(PushKind.offered(by: About(capabilities: ["teamNodeNotices"])) == [.request, .device, .decision, .teamNode])
        #expect(About.Capability.teamNodeNotices.rawValue == "teamNodeNotices")
        #expect(Ja.NotificationSettings.title(of: PushKind.teamNode) == "チームのノードが応答しなくなったとき、また応答したとき")
    }

    @Test("a broken rule is registered only toward a node that lists ruleActions, whatever else it lists, never toward one that has not said, and not when its switch is off")
    func brokenRulesOnlyWhereTheNodeSendsThem() {
        let all = NotificationPreferences.standard
        #expect(all.pushEventNames(offeredBy: About(capabilities: ["ruleActions"])) == ["request", "device", "decision", "rule"])
        #expect(all.pushEventNames(offeredBy: About(capabilities: ["agentMessages", "teamNodeNotices", "unitNotices"])) == ["request", "device", "decision", "reply", "teamNode", "unit"],
                "a node without ruleActions refuses the kind (400), and with it the whole registration")
        #expect(all.pushEventNames(offeredBy: nil) == ["request", "device", "decision"])
        #expect(NotificationPreferences(bannerKinds: [], pushKinds: [.rule]).pushEventNames(offeredBy: About(capabilities: [])) == [])
        #expect(NotificationPreferences(bannerKinds: [], pushKinds: [.request]).pushEventNames(offeredBy: About(capabilities: ["ruleActions"])) == ["request"], "one the owner turned off is not asked for")
        #expect(NotificationPreferences(bannerKinds: [], pushKinds: [.rule]).pushEventNames(offeredBy: About(capabilities: ["ruleActions"])) == ["rule"])
        #expect(PushKind.offered(by: About(capabilities: ["ruleActions"])) == [.request, .device, .decision, .rule])
        #expect(About.Capability.ruleActions.rawValue == "ruleActions")
        #expect(PushKind.rule.rawValue == "rule", "the node's name for the kind")
        #expect(Ja.NotificationSettings.title(of: PushKind.rule) == "決まりを守れていないとき")
    }

    @Test("a value stored before the kind rule existed turns it on, and a value that offered it and holds it off keeps it off")
    func theRuleSwitchStartsOnForAnExistingInstall() throws {
        let before = #"{"banners":["request"],"pushes":["request","decision","reply","teamNode","unit"],"offeredPushes":["request","device","decision","reply","teamNode","unit"]}"#
        #expect(try JSONDecoder().decode(NotificationPreferences.self, from: Data(before.utf8)).pushKinds.contains(.rule))
        let off = #"{"banners":["request"],"pushes":["request","decision"],"offeredPushes":["request","device","decision","reply","teamNode","unit","rule"]}"#
        #expect(try JSONDecoder().decode(NotificationPreferences.self, from: Data(off.utf8)).pushKinds.contains(.rule) == false)
    }

    @Test("an agent's change of a unit is registered only toward a node that lists unitNotices, whatever else it lists, and never toward one that has not said")
    func unitNoticesOnlyWhereTheNodeSendsThem() {
        let all = NotificationPreferences.standard
        #expect(all.pushEventNames(offeredBy: About(capabilities: ["unitNotices"])) == ["request", "device", "decision", "unit"])
        #expect(all.pushEventNames(offeredBy: About(capabilities: ["agentMessages", "teamNodeNotices", "unitNotices"])) == ["request", "device", "decision", "reply", "teamNode", "unit"])
        #expect(all.pushEventNames(offeredBy: About(capabilities: ["agentMessages", "teamNodeNotices"])) == ["request", "device", "decision", "reply", "teamNode"], "an older node would refuse the name (400)")
        #expect(all.pushEventNames(offeredBy: nil) == ["request", "device", "decision"])
        #expect(NotificationPreferences(bannerKinds: [], pushKinds: [.unit]).pushEventNames(offeredBy: About(capabilities: [])) == [])
        #expect(NotificationPreferences(bannerKinds: [], pushKinds: [.request]).pushEventNames(offeredBy: About(capabilities: ["unitNotices"])) == ["request"], "one the owner turned off is not asked for")
        #expect(PushKind.offered(by: About(capabilities: ["unitNotices"])) == [.request, .device, .decision, .unit])
        #expect(About.Capability.unitNotices.rawValue == "unitNotices")
        #expect(PushKind.unit.rawValue == "unit", "the node's name for the kind")
        #expect(Ja.NotificationSettings.title(of: PushKind.unit) == "エージェントが委任されたチームを変えたとき")
    }

    @Test("it is written as names, and what is read back is the same")
    func roundTrip() throws {
        let value = NotificationPreferences(bannerKinds: [.request, .blocked], pushKinds: [.device])
        let data = try JSONEncoder().encode(value)
        #expect(String(decoding: data, as: UTF8.self).contains(#""banners":["request","blocked"]"#))
        #expect(String(decoding: data, as: UTF8.self).contains(#""pushes":["device"]"#))
        #expect(try JSONDecoder().decode(NotificationPreferences.self, from: data) == value)
    }

    @Test("a name that is not known is dropped, and the others are kept")
    func unknownNames() throws {
        let text = #"{"banners":["request","teleport"],"pushes":["decision","fax"],"offeredPushes":["request","device","decision","reply","teamNode","unit","rule","fax"]}"#
        let value = try JSONDecoder().decode(NotificationPreferences.self, from: Data(text.utf8))
        #expect(value == NotificationPreferences(bannerKinds: [.request], pushKinds: [.decision]))
    }

    @Test("the push kinds the app offered are written with the choices")
    func writesWhatWasOffered() throws {
        let data = try JSONEncoder().encode(NotificationPreferences(bannerKinds: [], pushKinds: [.request]))
        #expect(String(decoding: data, as: UTF8.self).contains(#""offeredPushes":["request","device","decision","reply","teamNode","unit","rule"]"#))
    }

    @Test("a kind the app never offered to this owner is on, and one the owner turned off stays off, after a save and a read")
    func newKindsStartOn() throws {
        // Written by an app that knew three kinds, with the owner's device switch off.
        let text = #"{"banners":["request"],"pushes":["request","decision"],"offeredPushes":["request","device","decision"]}"#
        let value = try JSONDecoder().decode(NotificationPreferences.self, from: Data(text.utf8))
        #expect(value.pushKinds == [.request, .decision, .reply, .teamNode, .unit, .rule], "reply, teamNode, unit and rule were never offered: on; device was turned off: off")
        let again = try JSONDecoder().decode(NotificationPreferences.self, from: JSONEncoder().encode(value))
        #expect(again == value)
        var turnedOff = value
        turnedOff.pushKinds.remove(.teamNode)
        #expect(try JSONDecoder().decode(NotificationPreferences.self, from: JSONEncoder().encode(turnedOff)).pushKinds == [.request, .decision, .reply, .unit, .rule], "now that it was offered, off stays off")
    }

    @Test("a value written before the offered kinds were written has the three kinds of its time: reply, teamNode, unit and rule start on, a switch it holds stays")
    func theFirstFormat() throws {
        let text = #"{"banners":["request","device"],"pushes":["request","decision"]}"#
        let value = try JSONDecoder().decode(NotificationPreferences.self, from: Data(text.utf8))
        #expect(value.bannerKinds == [.request, .device])
        #expect(value.pushKinds == [.request, .decision, .reply, .teamNode, .unit, .rule], "device was off in it and stays off")
        let none = try JSONDecoder().decode(NotificationPreferences.self, from: Data(#"{"banners":[],"pushes":[]}"#.utf8))
        #expect(none.pushKinds == [.reply, .teamNode, .unit, .rule], "every kind it could name is off")
    }

    @Test("a stored value that is not readable is an error, not 'everything off'")
    func unreadable() {
        #expect(throws: (any Error).self) { try JSONDecoder().decode(NotificationPreferences.self, from: Data(#"{"banners":[]}"#.utf8)) }
    }
}

@MainActor
@Suite("NotificationPreferencesStore")
struct NotificationPreferencesStoreTests {
    @Test("it starts from what was kept, or from every kind on")
    func start() {
        #expect(NotificationPreferencesStore(storage: MemoryStorage()).preferences == .standard)
        let kept = NotificationPreferences(bannerKinds: [.device], pushKinds: [])
        #expect(NotificationPreferencesStore(storage: MemoryStorage(kept)).preferences == kept)
    }

    @Test("turning a banner or a push off or on is kept and told once; the same choice again is not")
    func changes() {
        let storage = MemoryStorage()
        var told: [NotificationPreferences] = []
        let store = NotificationPreferencesStore(storage: storage) { told.append($0) }
        store.setBanner(.blocked, isOn: false)
        store.setBanner(.blocked, isOn: false)
        store.setPush(.device, isOn: false)
        #expect(store.preferences.bannerKinds == Set(EventKind.allCases).subtracting([.blocked]))
        #expect(store.preferences.pushKinds == [.request, .decision, .reply, .teamNode, .unit, .rule])
        #expect(storage.load() == store.preferences)
        #expect(storage.saveCount == 2)
        #expect(told.count == 2 && told.last == store.preferences)
        store.setBanner(.blocked, isOn: true)
        store.setPush(.device, isOn: true)
        #expect(store.preferences == .standard)
        #expect(told.count == 4)
    }
}
