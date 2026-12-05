@testable import AgencyModel
import Foundation
import Testing

/// The settings' words are the web's (`web/src/i18n/ja/settingsScreen.ts`), and the devices screen's are the web's with the app in the place of the browser
/// (`devicesPage.ts`): each is read from the web's file, so that a change on either side fails here, and a word the web adds fails here until it is compared or named.
@Suite("The settings' and the devices' words are the web's")
struct SettingsWordsTieTests {
    private static func settingsPairs() -> [(key: String, args: [String], app: String)] {
        typealias W = Ja.Settings
        return [
            ("title", [], W.title),
            ("groups.security", [], W.security), ("groups.connections", [], W.connections), ("groups.notices", [], W.notifications), ("groups.look", [], W.display), ("groups.input", [], W.input),
            ("rows.browsers", [], W.title(of: .devices)), ("rows.confirm", [], W.title(of: .confirm)), ("rows.node", [], W.title(of: .node)),
            ("rows.speed", [], W.title(of: .speed)), ("rows.notices", [], W.title(of: .notice)), ("rows.voice", [], W.title(of: .voice)),
            ("about.browsers", [], W.lead(of: .devices)), ("about.confirm", [], W.lead(of: .confirm)), ("about.node", [], W.lead(of: .node)),
            ("about.speed", [], W.lead(of: .speed)), ("about.notices", [], W.lead(of: .notice)), ("about.voice", [], W.lead(of: .voice)),
            ("values.count", ["3"], W.devicesCount(3)), ("values.on", [], W.on), ("values.off", [], W.off), ("values.unreadable", [], W.unreadable), ("values.notMeasured", [], W.notMeasured), ("values.unavailable", [], W.unavailable),
            ("voice.use", [], W.Voice.use), ("voice.language", [], W.Voice.language), ("voice.agree", [], W.Voice.agree), ("voice.agreed", [], W.Voice.agreed),
        ]
    }

    /// The voice row's words that are tied here are the ones the app says as the web does (`voice.use`, `voice.language`, `voice.agree`, `voice.agreed`); the rest of the web's `voice.*`
    /// (where the audio is turned into words: the browser's service or recognizer there, the system's here) is named by its prefix in `nothingUnseen`, and the app's sentences for it are its own.
    ///
    /// What the web says in its settings that this app does not: the colour and language (the app follows the system), the page's own loading, back and failure
    /// words (the app's are the system's and the desk's), the node's address, version and state, the values the app does not show, and the organization section
    /// (the web's members and change history, which the app does not have in its settings), the web's account row (its first row, which opens the account's name and the sign-out of Access),
    /// and the recovery key row (its words are tied here when the app has the row, #2119).
    private static let notInTheAppYet: Set<String> = [
        "loading", "back", "failed.title", "failed.retry", "rows.look", "about.look",
        "node.address", "node.version", "node.state", "values.connected", "groups.org", "values.people",
        "rows.members", "rows.history", "about.members", "about.history", "rows.account",
        "rows.recoveryKey", "about.recoveryKey", "values.keyMade", "values.keyNotMade", "values.keyNotKnown",
        "recoveryKey.made", "recoveryKey.madeOn", "recoveryKey.notMade", "recoveryKey.notKnown", "recoveryKey.toMake", "recoveryKey.toReplace", "recoveryKey.words",
        "rows.plugins", "about.plugins", "values.pluginsOn",
    ]

    @Test("each word of the settings is the web's")
    func settings() throws {
        let web = try WebWords.named("settingsScreen")
        for (key, args, app) in Self.settingsPairs() {
            let word = try #require(web.text(key, args), "the web has no \(key)")
            #expect(app == word, "\(key): the app says \(app), the web says \(word)")
        }
    }

    @Test("the web has no setting word that is neither compared nor named")
    func nothingUnseen() throws {
        let web = try WebWords.named("settingsScreen")
        let voice = Set(web.entries.keys.filter { $0.hasPrefix("voice.") })
        let seen = Set(Self.settingsPairs().map(\.key)).union(Self.notInTheAppYet).union(voice)
        #expect(Set(web.entries.keys).subtracting(seen).isEmpty, "the web has words that are neither compared nor named: \(Set(web.entries.keys).subtracting(seen).sorted())")
        #expect(seen.subtracting(voice).subtracting(Set(web.entries.keys)).isEmpty, "named here and gone from the web: \(seen.subtracting(voice).subtracting(Set(web.entries.keys)).sorted())")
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
            ("remove.button", [], W.Remove.button), ("remove.buttonFor", ["Pixel"], W.Remove.buttonFor("Pixel")), ("remove.title", ["Pixel"], W.Remove.title("Pixel")),
            ("remove.body", ["Pixel", "A-B"], W.Remove.body("Pixel", code: "A-B")), ("remove.fromOrgs", ["acme"], W.Remove.fromOrgs("acme")),
            ("remove.thisDevice", [], W.Remove.thisDevice), ("remove.removedThis", [], W.Remove.thisDeviceRemoved),
            ("remove.newKeyFailed", ["no"], W.Remove.keyNotMade("no")), ("remove.confirm", [], W.Remove.confirm), ("remove.cancel", [], W.Remove.cancel),
            ("remove.removing", [], W.Remove.removing), ("remove.removed", ["Pixel"], W.Remove.removed("Pixel")),
            ("remove.last", ["Pixel", "acme"], W.Remove.last("Pixel", orgs: "acme")), ("remove.failed", ["no"], W.Remove.failed("no")),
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
