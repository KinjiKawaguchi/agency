@testable import AgencyProtocol
import Testing

@Suite("The node's rule for an id")
struct IdFormTests {
    @Test("ids the node makes are valid, up to forty characters", arguments: ["a", "app", "acme-2", "0-a", "9", String(repeating: "a", count: 40)])
    func valid(id: String) {
        #expect(IdForm.isValid(id))
    }

    @Test("anything else is not an id: empty, a capital, a hyphen first, a space, a slash, a dot, an underscore, a non-ASCII letter, a combining mark, forty-one characters", arguments: [
        "", "App", "-app", "my app", "a/b", "a.b", "a_b", "é", "e\u{301}", "a\n", "a\u{202E}b", String(repeating: "a", count: 41),
    ])
    func invalid(id: String) {
        #expect(!IdForm.isValid(id))
    }
}
