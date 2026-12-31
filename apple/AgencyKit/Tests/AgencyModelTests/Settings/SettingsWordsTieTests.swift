@testable import AgencyModel
import Foundation
import Testing

/// The settings' words are the web's (`web/src/i18n/ja/settingsScreen.ts`), and the devices screen's are the web's with the app in the place of the browser
/// (`devicesPage.ts`, `deviceRemoval.ts`): each is read from the web's file, so that a change on either side fails here, and a word the web adds that the app does not draw yet does not fail here: the part that draws it compares it.
@Suite("The settings' and the devices' words are the web's")
struct SettingsWordsTieTests {
    private static func settingsPairs() -> [(key: String, args: [String], app: String)] {
        typealias W = Ja.Settings
        return [
            ("title", [], W.title), ("rows.account", [], W.title(of: .account)),
            ("groups.security", [], W.security), ("groups.connections", [], W.connections), ("groups.notices", [], W.notifications), ("groups.look", [], W.display), ("groups.input", [], W.input),
            ("rows.browsers", [], W.title(of: .devices)), ("rows.confirm", [], W.title(of: .confirm)), ("rows.node", [], W.title(of: .node)),
            ("rows.speed", [], W.title(of: .speed)), ("rows.recoveryKey", [], W.title(of: .recoveryKey)), ("rows.notices", [], W.title(of: .notice)), ("rows.voice", [], W.title(of: .voice)),
            ("about.browsers", [], W.lead(of: .devices)), ("about.confirm", [], W.lead(of: .confirm)), ("about.node", [], W.lead(of: .node)),
            ("about.speed", [], W.lead(of: .speed)), ("about.recoveryKey", [], W.lead(of: .recoveryKey)), ("about.notices", [], W.lead(of: .notice)), ("about.voice", [], W.lead(of: .voice)),
            ("rows.history", [], W.title(of: .history)),
            ("values.count", ["3"], W.devicesCount(3)), ("values.on", [], W.on), ("values.off", [], W.off), ("values.unreadable", [], W.unreadable), ("values.notMeasured", [], W.notMeasured), ("values.unavailable", [], W.unavailable),
            ("values.keyMade", [], W.RecoveryKey.value(.made)), ("values.keyNotMade", [], W.RecoveryKey.value(.notMade)), ("values.keyNotKnown", [], W.RecoveryKey.value(.notKnown)),
            ("recoveryKey.made", ["acme"], W.RecoveryKey.made("acme")), ("recoveryKey.madeOn", ["acme", "2026年12月3日"], W.RecoveryKey.madeOn("acme", "2026年12月3日")),
            ("recoveryKey.notMade", ["acme"], W.RecoveryKey.notMade("acme")), ("recoveryKey.notKnown", ["acme"], W.RecoveryKey.notKnown("acme")),
            ("recoveryKey.toMake", [], W.RecoveryKey.toMake), ("recoveryKey.toReplace", [], W.RecoveryKey.toReplace), ("recoveryKey.words", [], W.RecoveryKey.words),
            ("voice.use", [], W.Voice.use), ("voice.language", [], W.Voice.language),
        ]
    }

    @Test("each word of the settings is the web's")
    func settings() throws {
        let web = try WebWords.named("settingsScreen")
        let differences = web.mismatches(Self.settingsPairs())
        #expect(differences.isEmpty, Comment(rawValue: differences.joined(separator: "\n")))
    }

    /// The web names this browser, and the app names itself: the words are the same with the one name changed.
    private static func asApp(_ text: String) -> String {
        [("いま使っているブラウザ", "いま使っているアプリ"), ("このブラウザ", "このアプリ"), ("そのあとブラウザは", "そのあとアプリは"), ("新しいブラウザとして", "新しいアプリとして")]
            .reduce(text) { $0.replacingOccurrences(of: $1.0, with: $1.1) }
    }

    private static func devicePairs() -> [(key: String, args: [String], app: String)] {
        typealias W = Ja.Devices
        return [
            ("title", [], W.title), ("intro", [], W.intro), ("thisDevice", [], W.thisDevice), ("codeLabel", [], W.codeLabel),
            ("thisOne", [], W.thisOne),
            ("compare", [], W.compare), ("confirm", [], W.confirm), ("nowhereToAdd", [], W.nowhereToAdd),
            ("addedOn", ["Nov 1"], W.addedOn("Nov 1")), ("requestedAt", ["Nov 1"], W.requestedAt("Nov 1")), ("codeOf", ["Pixel"], W.codeOf("Pixel")),
            ("confirmed", ["Pixel"], W.confirmed("Pixel")),
            ("plan.adds", ["acme、beta"], W.Plan.adds(["acme", "beta"])), ("plan.waits", ["acme、beta"], W.Plan.waits(["acme", "beta"])),
            ("ask", [], Ja.Device.add), ("lacking.ask", ["acme、beta"], W.Lacking.ask(["acme", "beta"])),
            ("lacking.title", ["acme、beta"], W.Lacking.title(["acme", "beta"])), ("lacking.lead", ["acme、beta"], W.Lacking.lead(["acme", "beta"])),
            ("remove.button", [], W.Remove.button), ("remove.buttonFor", ["Pixel"], W.Remove.buttonFor("Pixel")), ("remove.last", ["Pixel", "acme"], W.Remove.last("Pixel", orgs: "acme")),
        ]
    }

    /// What the question before a removal says: the web keeps it in a file of its own (`deviceRemoval.ts`).
    private static func removalPairs() -> [(key: String, args: [String], app: String)] {
        typealias W = Ja.Devices
        return [
            ("title", ["Pixel"], W.Remove.title("Pixel")), ("body", ["Pixel", "A-B"], W.Remove.body("Pixel", code: "A-B")), ("fromOrgs", ["acme"], W.Remove.fromOrgs("acme")),
            ("thisDevice", [], W.Remove.thisDevice), ("removedThis", [], W.Remove.thisDeviceRemoved), ("newKeyFailed", ["no"], W.Remove.keyNotMade("no")),
            ("confirm", [], W.Remove.confirm), ("cancel", [], W.Remove.cancel), ("removing", [], W.Remove.removing),
            ("removed", ["Pixel"], W.Remove.removed("Pixel")), ("failed", [], W.Remove.failed),
        ]
    }

    @Test("each word of the devices screen is the web's, with this app in the place of this browser")
    func devices() throws {
        for (file, pairs) in [("devicesPage", Self.devicePairs()), ("deviceRemoval", Self.removalPairs())] {
            let web = try WebWords.named(file)
            for (key, args, app) in pairs {
                let word = try #require(web.text(key, args), "the web's \(file).ts has no \(key)")
                #expect(app == Self.asApp(word), "\(file) \(key): the app says \(app), the web says \(word)")
            }
        }
    }
}
