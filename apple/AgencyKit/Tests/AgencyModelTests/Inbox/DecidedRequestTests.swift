@testable import AgencyAPI
@testable import AgencyModel
import Foundation
import Testing

/// A recent decision opened to read (agency#4664): the request it answered with the option chosen marked, and the words sent with it.
@Suite("A recent decision opens its request, read only, with the chosen option shown")
struct DecidedRequestTests {
    /// The node's own example of one decision (`testdata/client/decision-entry.json`), changed in the members `changes` names; a member set to `NSNull` is left out.
    private func entry(_ changes: [String: Any] = [:], request: [String: Any]? = nil) throws -> DecisionEntry {
        var object = try Fixture.object("decision-entry")
        for (key, value) in changes { object[key] = value is NSNull ? nil : value }
        if let request {
            var kept = object["request"] as! [String: Any]
            for (key, value) in request { kept[key] = value }
            object["request"] = kept
        }
        return try JSONDecoder().decode(DecisionEntry.self, from: JSONSerialization.data(withJSONObject: object))
    }

    private let options: [[String: Any]] = [
        ["key": "a", "text": "高", "isRecommended": true],
        ["key": "b", "text": "低", "isRecommended": false, "detail": "安い"],
    ]

    @Test("the chosen option is the one marked, and the others are shown unmarked")
    func chosenIsMarked() throws {
        let decided = DecidedRequest(entry: try entry(request: ["options": options]), loaded: nil)
        #expect(decided.options.map(\.id) == ["a", "b"])
        #expect(decided.options.map(\.isChosen) == [false, true])
        #expect(decided.chosenLine == nil, "the chosen option is on the screen, so there is no other line for it")
    }

    @Test("a choice no option shown is says what was chosen in the log's words, or the choice itself")
    func chosenLine() throws {
        #expect(DecidedRequest(entry: try entry(), loaded: nil).chosenLine == "b")
        #expect(DecidedRequest(entry: try entry(["choiceLabel": "低い方"]), loaded: nil).chosenLine == "低い方")
        #expect(DecidedRequest(entry: try entry(["choice": NSNull()]), loaded: nil).chosenLine == nil, "a comment chose nothing")
    }

    @Test("the title is the request's as it was, else the log's, else what the decision answered")
    func title() throws {
        #expect(DecidedRequest(entry: try entry(), loaded: nil).title == "Ship it?")
        let kept = try entry(["title": "From the log"])
        #expect(DecidedRequest(entry: kept, loaded: nil).title == "Ship it?")
        let gone = try entry(["title": "From the log", "request": NSNull()])
        #expect(DecidedRequest(entry: gone, loaded: nil).title == "From the log")
        #expect(DecidedRequest(entry: try entry(["request": NSNull()]), loaded: nil).title == "r-2")
    }

    @Test("a decision whose request the node did not keep has no item to read, and still says what was decided")
    func notKept() throws {
        let gone = DecidedRequest(entry: try entry(["request": NSNull(), "text": "待って"]), loaded: nil)
        #expect(gone.item == nil && gone.options.isEmpty)
        #expect(gone.chosenLine == "b")
        #expect(gone.words?.text == "待って")
        #expect(DecidedRequest(entry: try entry(), loaded: nil).item != nil)
    }

    @Test("the words sent with a decision are a note, and with no choice they are a comment; none written shows none")
    func words() throws {
        let note = DecidedRequest(entry: try entry(["text": "条件つき"]), loaded: nil).words
        #expect(note?.text == "条件つき" && note?.isComment == false)
        let comment = DecidedRequest(entry: try entry(["text": "待って", "choice": NSNull()]), loaded: nil).words
        #expect(comment?.isComment == true)
        #expect(DecidedRequest(entry: try entry(), loaded: nil).words == nil)
    }

    @Test("a decision the node refused says so")
    func refused() throws {
        #expect(!DecidedRequest(entry: try entry(), loaded: nil).isRefused)
        let refused = try entry(["state": ["kind": "refused", "message": "no"]])
        #expect(DecidedRequest(entry: refused, loaded: nil).isRefused)
    }

    @Test("a decision is opened by a key no request has, and the key says which")
    func key() {
        let key = DecidedKey.key(of: "0101")
        #expect(DecidedKey.decisionID(in: key) == "0101" && DecidedKey.isKey(key))
        #expect(!DecidedKey.isKey(DeskItem.key(org: "acme", team: "app", request: "r-1")))
        #expect(DecidedKey.decisionID(in: "acme:app:r-1") == nil)
    }

    @Test("a decision that is open stays open when the desk is read, though no request of the inbox is it")
    func openDecisionStays() {
        var selection = InboxSelection()
        selection.select(DecidedKey.key(of: "0101"), among: [])
        selection.keep(among: [], isReadEnded: true)
        #expect(selection.itemID == DecidedKey.key(of: "0101"))
        #expect(!selection.isAbsent(from: []))
        var request = InboxSelection()
        request.select("acme:app:r-1", among: [])
        request.keep(among: [], isReadEnded: true)
        #expect(request.itemID == nil, "a request that is not in the inbox is still let go of")
    }
}
