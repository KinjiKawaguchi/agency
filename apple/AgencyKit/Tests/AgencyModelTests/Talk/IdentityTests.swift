@testable import AgencyAPI
@testable import AgencyModel
import Foundation
import Testing

@Suite("Faces")
struct IdentityTests {
    @Test("initials: a number keeps its letter and digits, capitals give two, a name gives two letters, 花子 gives one")
    func initials() {
        #expect(Identity.initials(of: "Build1") == "B1")
        #expect(Identity.initials(of: "build12") == "B12")
        #expect(Identity.initials(of: "TechLead") == "TL")
        #expect(Identity.initials(of: "Alice") == "Al")
        #expect(Identity.initials(of: "backend") == "Ba")
        #expect(Identity.initials(of: "x") == "X")
        #expect(Identity.initials(of: "花子") == "花")
        #expect(Identity.initials(of: "") == "")
    }

    @Test("a name with digits in the middle, or a digit first, is not a numbered name")
    func notNumbered() {
        #expect(Identity.initials(of: "a1b") == "A1")
        #expect(Identity.initials(of: "1abc") == "1a")
        #expect(Identity.initials(of: "12") == "12")
    }

    @Test("the hue is stable, in 1 to 8, and the same as the web client's for the same name")
    func hue() {
        #expect(Identity.hue(of: "Backend") == Identity.hue(of: "Backend"))
        for name in ["", "Lead", "Backend", "Frontend", "Docs", "Alice", "花子", "🚀"] {
            #expect((1...8).contains(Identity.hue(of: name)))
        }
        // The web: hash = (hash * 31 + codePoint) >>> 0, then hash % 8 + 1.
        #expect(Identity.hue(of: "a") == 97 % 8 + 1)
        #expect(Identity.hue(of: "ab") == (97 * 31 + 98) % 8 + 1)
    }
}
