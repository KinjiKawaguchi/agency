@testable import AgencyModel
import Foundation
import Testing

@Suite("Device rename words")
struct DeviceRenameWordsTests {
    @Test("the words are the web's, with this app's word for the device")
    func words() throws {
        typealias W = Ja.Devices.Rename
        let web = try WebWords.named("devicesPage")
        let differences = web.mismatches([
            ("rename.button", [], W.button), ("rename.buttonFor", ["Old phone"], W.buttonFor("Old phone")), ("rename.formFor", ["Old phone"], W.formFor("Old phone")),
            ("rename.field", [], W.field), ("rename.save", [], W.save), ("rename.saving", [], W.saving), ("rename.cancel", [], W.cancel),
            ("rename.problems.empty", [], W.empty), ("rename.problems.long", [], W.long),
            ("rename.renamed", ["Work phone"], W.renamed("Work phone")), ("rename.renamedIn", ["Work phone", "acme、beta"], W.renamedIn("Work phone", orgs: "acme、beta")),
            ("rename.stillOld", ["beta"], W.stillOld("beta")), ("rename.failedIn", ["beta", "no"], W.failedIn("beta", reason: "no")),
            ("rename.gone", [], W.gone), ("rename.failed", ["no"], W.failed("no")),
        ])
        #expect(differences.isEmpty, Comment(rawValue: differences.joined(separator: "\n")))
        #expect(W.notAddedIn("beta") == "このアプリはbetaに追加されていないため、そこでは新しい名前に署名できません。")
        #expect(W.apart([("Old phone", "acme、lab"), ("Phone", "beta")]) == "組織によって名前が違います: acme、labではOld phone、betaではPhone。")
        #expect(W.pendingRoot(command: "agency root-sign") == "新しい名前を送りました。組織の鍵のノードが署名すると有効になります。そのノードで agency root-sign を実行してください。")
    }
}
