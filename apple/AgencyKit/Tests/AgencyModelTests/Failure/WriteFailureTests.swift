@testable import AgencyAPI
@testable import AgencyModel
import Foundation
import Testing

/// What a failed write says of what happened is the web's (`api/writeFailure.ts`): by the status of the node's answer, in its words, with the node's reason only for a 400 and a
/// 409, quoted once and holding nothing that could end the quotation or reorder the line.
@Suite("What a failed write says")
struct WriteFailureTests {
    private let reason = "only the owner writes"

    @Test("the words are the web's, read from the web's file")
    func wordsTie() throws {
        let web = try WebWords.named("shell")
        let differences = web.mismatches([
            ("unreachable", [], Ja.Failure.Write.unreachable), ("couldNotAnswer", [], Ja.Failure.Write.couldNotAnswer),
            ("writeForbidden", [], Ja.Failure.Write.forbidden), ("writeGone", [], Ja.Failure.Write.gone), ("writeTooLarge", [], Ja.Failure.Write.tooLarge),
            ("writeBusy", [], Ja.Failure.Write.busy), ("writeNotAccepted", [], Ja.Failure.Write.notAccepted),
            ("writeRefused", ["only the owner writes"], Ja.Failure.Write.refused("only the owner writes")),
        ])
        #expect(differences.isEmpty, Comment(rawValue: differences.joined(separator: "\n")))
    }

    @Test("it says what happened by what the node answered")
    func byStatus() {
        #expect(WriteFailure.tail(status: nil, reason: reason) == Ja.Failure.Write.unreachable)
        #expect(WriteFailure.tail(status: 403, reason: reason) == Ja.Failure.Write.forbidden)
        #expect(WriteFailure.tail(status: 404, reason: reason) == Ja.Failure.Write.gone)
        #expect(WriteFailure.tail(status: 413, reason: reason) == Ja.Failure.Write.tooLarge)
        #expect(WriteFailure.tail(status: 429, reason: reason) == Ja.Failure.Write.busy)
        for status in [408, 425, 500, 502, 503, 302, 399, 599] {
            #expect(WriteFailure.tail(status: status, reason: reason) == Ja.Failure.Write.couldNotAnswer, "\(status)")
        }
        for status in [401, 405, 410, 415, 422] {
            #expect(WriteFailure.tail(status: status, reason: reason) == Ja.Failure.Write.notAccepted, "\(status)")
        }
    }

    @Test("the node's own reason is shown for a 400 and a 409 and no other status")
    func reasonOnlyForARefusal() {
        for status in [400, 409] { #expect(WriteFailure.tail(status: status, reason: reason) == Ja.Failure.Write.refused(reason), "\(status)") }
        for status in [nil, 401, 403, 404, 408, 413, 422, 425, 429, 500, 503] {
            #expect(!WriteFailure.tail(status: status, reason: reason).contains(reason), "\(String(describing: status))")
        }
    }

    @Test("a refusal with no reason says only that it was not accepted, and a reason of marks and spaces is none")
    func noReason() {
        #expect(WriteFailure.tail(status: 409, reason: nil) == Ja.Failure.Write.notAccepted)
        #expect(WriteFailure.tail(status: 409, reason: "") == Ja.Failure.Write.notAccepted)
        #expect(WriteFailure.tail(status: 400, reason: "  \n ") == Ja.Failure.Write.notAccepted)
        #expect(WriteFailure.tail(status: 400, reason: "「」 “ ” \"") == Ja.Failure.Write.notAccepted)
    }

    @Test("a reason holds no quotation mark, no hidden character and no more than 200 code points")
    func quotedReason() {
        #expect(WriteFailure.quotableReason("say \"no\" or 「yes」 or “maybe”") == "say no or yes or maybe")
        #expect(WriteFailure.quotableReason("it's the owner’s") == "it's the owner’s", "the two apostrophes are in words")
        #expect(WriteFailure.quotableReason("a″b\u{2EE}c") == "abc", "the double primes close a quotation in some fonts")
        #expect(WriteFailure.quotableReason("only the \u{202E}owner") == "only the ?owner", "a character that reorders the line is shown as ?")
        #expect(WriteFailure.quotableReason("  spaced \u{FEFF}") == "spaced")
        let long = String(repeating: "あ", count: 300)
        let cut = WriteFailure.quotableReason(long)
        #expect(cut.unicodeScalars.count == 200 && cut.hasSuffix("…") && cut.hasPrefix("あ"))
        #expect(WriteFailure.quotableReason(String(repeating: "𠮷", count: 200)).unicodeScalars.count == 200, "a character outside the first plane counts once, and 200 is not cut")
        #expect(WriteFailure.quotableReason(String(repeating: "𠮷", count: 201)).unicodeScalars.count == 200)
    }

    @MainActor
    @Test("an error is said by its answer, a lost connection as not reaching the node, and a stop of the app's own as it is")
    func byError() {
        #expect(WriteFailure.tail(of: NodeError.http(status: 409, message: reason)) == Ja.Failure.Write.refused(reason))
        #expect(WriteFailure.tail(of: NodeError.http(status: 403, message: nil)) == Ja.Failure.Write.forbidden)
        #expect(WriteFailure.tail(of: NodeError.busy(status: 429, message: nil, retryAfter: 3)) == Ja.Failure.Write.busy)
        #expect(WriteFailure.tail(of: URLError(.timedOut)) == Ja.Failure.Write.unreachable)
        #expect(WriteFailure.tail(of: NodeError.sessionExpired) == Ja.Desk.signInEnded, "an ended sign-in says the app's words for it")
        #expect(WriteFailure.tail(of: NodeError.unreadable("x")) == Ja.Failure.unreadable)
    }
}
