@testable import AgencyModel
import Foundation
import Testing

/// The words of the banners (the web's `notices.ts`), of the changes that wait for the org's key (`rootChanges.ts`) and of the recovery (`desk.ts`) are the web's, letter for letter:
/// each is read from the web's file, so that a change on either side fails here. A word that depends on a number is two words in the web's file (`device.if`, `device.else`).
@Suite("The banners' and the org key's words are the web's")
struct NoticeWordsTieTests {
    private typealias Pair = (key: String, args: [String], app: String)

    private func compare(_ file: String, _ pairs: [Pair]) throws {
        let web = try WebWords.named(file)
        let differences = web.mismatches(pairs)
        #expect(differences.isEmpty, Comment(rawValue: differences.joined(separator: "\n")))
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
        try compare("rootChanges", [
            ("title", ["3"], W.title(count: 3)), ("item", ["a change", "acme", "Nov 1"], W.item("a change", org: "acme", when: "Nov 1")),
            ("addMember", ["Carol", "carol"], W.addMember(label: "Carol", member: "carol")),
            ("addDevice", ["Pixel", "bob"], W.addDevice(label: "Pixel", member: "bob")),
            ("removeDevice", ["d-1", "bob"], W.removeDevice(device: "d-1", member: "bob")),
            ("renameDevice", ["d-1", "Work phone", "bob"], W.renameDevice(device: "d-1", label: "Work phone", member: "bob")),
            ("held.claimSeat", ["s1", "iPhone"], W.claimSeat(seat: "s1", label: "iPhone")),
            ("held.setAim", ["app", "P-12", "Sign-ups"], W.setAim(team: "app", epic: "P-12", kpi: "Sign-ups")),
            ("held.changeAim", ["app", "P-12", "Sign-ups", "Revenue"], W.changeAim(team: "app", epic: "P-12", from: "Sign-ups", to: "Revenue")),
            ("held.clearAim", ["app", "P-12", "Sign-ups"], W.clearAim(team: "app", epic: "P-12", kpi: "Sign-ups")),
            ("held.setTarget", ["Web", "Sign-ups", "500", "2026-12-31"], W.setTarget(unit: "Web", kpi: "Sign-ups", value: "500", by: "2026-12-31")),
            ("held.changeTarget", ["Web", "Sign-ups", "300", "2026-12-01", "500", "2026-12-31"], W.changeTarget(unit: "Web", kpi: "Sign-ups", currentValue: "300", currentBy: "2026-12-01", value: "500", by: "2026-12-31")),
            ("held.clearTarget", ["Web", "Sign-ups"], W.clearTarget(unit: "Web", kpi: "Sign-ups")),
            ("held.setUnitBudget", ["Web", "500"], W.setUnitBudget(unit: "Web", usd: 500)),
            ("held.changeUnitBudget", ["Web", "300", "500"], W.changeUnitBudget(unit: "Web", from: 300, to: 500)),
            ("held.clearUnitBudget", ["Web", "500"], W.clearUnitBudget(unit: "Web", usd: 500)),
            ("held.addKpi", ["Sign-ups", "件", "高いほどよい"], W.addKpi(kpi: "Sign-ups", unit: "件", better: "高いほどよい")),
            ("held.kpiUnits.percent", [], W.kpiPercent), ("held.kpiUnits.count", [], W.kpiCount), ("held.kpiUnits.ratio", [], W.kpiRatio),
            ("held.kpiUnits.seconds", [], W.kpiSeconds), ("held.kpiUnits.usd", [], W.kpiUSD),
            ("held.kpiBetter.higher", [], W.kpiHigher), ("held.kpiBetter.lower", [], W.kpiLower),
            ("held.talkWithBrowsers", ["app"], W.talkWithBrowsers(team: "app")),
            ("held.talkWithHardwareOnly", ["app"], W.talkWithHardwareOnly(team: "app")),
            ("held.unitChange", ["bot-1", "Web", "add member erin (Erin); remove device d2 of bob"], W.unitChange(agent: "bot-1", unit: "Web", changes: ["add member erin (Erin)", "remove device d2 of bob"])),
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
