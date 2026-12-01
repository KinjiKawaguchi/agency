@testable import AgencyModel
import Foundation
import Testing

/// The words of the banners (the web's `notices.ts`), of the changes that wait for the org's key and of the recovery (the web's `desk.ts`) are the web's, letter for letter:
/// each is read from the web's file, so that a change on either side fails here. A word that depends on a number is two words in the web's file (`device.if`, `device.else`).
@Suite("The banners' and the org key's words are the web's")
struct NoticeWordsTieTests {
    private typealias Pair = (key: String, args: [String], app: String)

    private func compare(_ file: String, _ pairs: [Pair]) throws {
        let web = try WebWords.named(file)
        for (key, args, app) in pairs {
            let word = try #require(web.text(key, args), "the web has no \(key)")
            #expect(app == word, "\(key): the app says \(app), the web says \(word)")
        }
    }

    @Test("each banner is the web's, for one and for many")
    func banners() throws {
        try compare("notices", [
            ("request.if", ["1", "Plan", "app"], Ja.News.request(team: "app", title: "Plan")), ("request.else", ["3", "", ""], Ja.News.requests(3)),
            ("participant.if", ["1", "Lead"], Ja.News.participant(label: "Lead")), ("participant.else", ["4", ""], Ja.News.participants(4)),
            ("blocked.else", ["3", "", "", ""], Ja.News.blockedMany(3)),
            ("device.if", ["1", "Pixel"], Ja.News.device(label: "Pixel")), ("device.else", ["3", ""], Ja.News.devices(3)),
        ])
    }

    @Test("the changes that wait for the org's key and their items are the web's")
    func rootChanges() throws {
        typealias W = Ja.RootChanges
        try compare("desk", [
            ("rootChanges.title", ["3"], W.title(count: 3)), ("rootChanges.item", ["a change", "acme", "Nov 1"], W.item("a change", org: "acme", when: "Nov 1")),
            ("rootChanges.addMember", ["Carol", "carol"], W.addMember(label: "Carol", member: "carol")),
            ("rootChanges.addDevice", ["Pixel", "bob"], W.addDevice(label: "Pixel", member: "bob")),
            ("rootChanges.removeDevice", ["d-1", "bob"], W.removeDevice(device: "d-1", member: "bob")),
        ])
    }

    @Test("the recovery of an org's key is told in the web's words")
    func recovery() throws {
        typealias W = Ja.Recovery
        try compare("desk", [
            ("recovery.started", ["acme"], W.title(org: "acme")), ("recovery.underway", ["acme"], W.titleForMember(org: "acme")),
            ("recovery.ifNotYou", [], W.notYours), ("recovery.ownerCanCancel", [], W.ownerCanCancel),
            ("recovery.newRootKey", ["ab12"], W.newRootKey("ab12")), ("recovery.replacesRecoveryKey", [], W.replacesRecoveryKey),
        ])
    }
}
