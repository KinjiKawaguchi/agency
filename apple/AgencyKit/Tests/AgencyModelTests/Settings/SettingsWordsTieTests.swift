@testable import AgencyModel
import Foundation
import Testing

/// The settings' words are the web's (`web/src/i18n/ja/settingsScreen.ts`), and the devices screen's are the web's with the app in the place of the browser
/// (`devicesPage.ts`): each is read from the web's file, so that a change on either side fails here, and a word the web adds that the app does not draw yet does not fail here: the part that draws it compares it.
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
            ("rows.history", [], W.title(of: .history)), ("about.history", [], W.lead(of: .history)),
            ("values.count", ["3"], W.devicesCount(3)), ("values.on", [], W.on), ("values.off", [], W.off), ("values.unreadable", [], W.unreadable), ("values.notMeasured", [], W.notMeasured), ("values.unavailable", [], W.unavailable),
            ("values.keyMade", [], W.RecoveryKey.value(.made)), ("values.keyNotMade", [], W.RecoveryKey.value(.notMade)), ("values.keyNotKnown", [], W.RecoveryKey.value(.notKnown)),
            ("recoveryKey.made", ["acme"], W.RecoveryKey.made("acme")), ("recoveryKey.madeOn", ["acme", "2026年12月3日"], W.RecoveryKey.madeOn("acme", "2026年12月3日")),
            ("recoveryKey.notMade", ["acme"], W.RecoveryKey.notMade("acme")), ("recoveryKey.notKnown", ["acme"], W.RecoveryKey.notKnown("acme")),
            ("recoveryKey.toMake", [], W.RecoveryKey.toMake), ("recoveryKey.toReplace", [], W.RecoveryKey.toReplace), ("recoveryKey.words", [], W.RecoveryKey.words),
            ("voice.use", [], W.Voice.use), ("voice.language", [], W.Voice.language), ("voice.agree", [], W.Voice.agree), ("voice.agreed", [], W.Voice.agreed),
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
            ("title", [], W.title), ("intro", [], W.intro), ("thisDevice", [], W.thisDevice), ("codeLabel", [], W.codeLabel), ("added", [], W.added),
            ("yourDevices", [], W.yourDevices), ("thisOne", [], W.thisOne), ("requests", [], W.requests), ("noRequests", [], W.noRequests),
            ("compare", [], W.compare), ("confirm", [], W.confirm), ("nowhereToAdd", [], W.nowhereToAdd), ("addedAs", ["d-1"], W.addedAs("d-1")),
            ("addedOn", ["Nov 1"], W.addedOn("Nov 1")), ("requestedAt", ["Nov 1"], W.requestedAt("Nov 1")), ("codeOf", ["Pixel"], W.codeOf("Pixel")),
            ("confirmed", ["Pixel"], W.confirmed("Pixel")),
            ("plan.adds", ["acme、beta"], W.Plan.adds(["acme", "beta"])), ("plan.waits", ["acme、beta"], W.Plan.waits(["acme", "beta"])),
            ("lacking.title", [], W.Lacking.title), ("lacking.lead", ["acme、beta"], W.Lacking.lead(["acme", "beta"])),
            ("lacking.waiting", ["acme、beta"], W.Lacking.waiting(["acme", "beta"])),
            ("remove.button", [], W.Remove.button), ("remove.buttonFor", ["Pixel"], W.Remove.buttonFor("Pixel")), ("remove.title", ["Pixel"], W.Remove.title("Pixel")),
            ("remove.body", ["Pixel", "A-B"], W.Remove.body("Pixel", code: "A-B")), ("remove.fromOrgs", ["acme"], W.Remove.fromOrgs("acme")),
            ("remove.thisDevice", [], W.Remove.thisDevice), ("remove.removedThis", [], W.Remove.thisDeviceRemoved),
            ("remove.newKeyFailed", ["no"], W.Remove.keyNotMade("no")), ("remove.confirm", [], W.Remove.confirm), ("remove.cancel", [], W.Remove.cancel),
            ("remove.removing", [], W.Remove.removing), ("remove.removed", ["Pixel"], W.Remove.removed("Pixel")),
            ("remove.last", ["Pixel", "acme"], W.Remove.last("Pixel", orgs: "acme")),
            ("remove.failed", [], W.Remove.failed),
        ]
    }

    @Test("each word of the devices screen is the web's, with this app in the place of this browser")
    func devices() throws {
        let web = try WebWords.named("devicesPage")
        for (key, args, app) in Self.devicePairs() {
            let word = try #require(web.text(key, args), "the web has no \(key)")
            #expect(app == Self.asApp(word), "\(key): the app says \(app), the web says \(word)")
        }
    }
}
