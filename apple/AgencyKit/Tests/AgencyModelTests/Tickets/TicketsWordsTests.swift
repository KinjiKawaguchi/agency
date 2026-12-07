import Foundation
@testable import AgencyModel
import Testing

@Suite("The words of a ticket's priority")
struct TicketsWordsTests {
    @Test("the apps say what the web says: the words are read from the web's Japanese dictionary")
    func sameWordsAsTheWeb() throws {
        var url = URL(fileURLWithPath: #filePath)
        for _ in 0..<6 { url.deleteLastPathComponent() }
        let web = try String(contentsOf: url.appendingPathComponent("web/src/i18n/ja/tickets.ts"), encoding: .utf8)
        func word(_ key: String) -> String? {
            guard let range = web.range(of: #"\b"# + key + #": '([^']*)'"#, options: .regularExpression) else { return nil }
            let found = String(web[range])
            return String(found.dropFirst(key.count + 3).dropLast())
        }
        let pairs: [(String, String)] = [
            ("highest", Ja.Tickets.priority(.highest)), ("high", Ja.Tickets.priority(.high)), ("medium", Ja.Tickets.priority(.medium)),
            ("low", Ja.Tickets.priority(.low)), ("deferred", Ja.Tickets.priority(.deferred)),
        ]
        for (key, apps) in pairs {
            #expect(word(key) == apps, "\(key): the web says \(word(key) ?? "nothing"), the apps \(apps)")
        }
    }
}
