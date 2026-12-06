import AgencyAPI
import AgencyProtocol
import Foundation

/// What a write that failed was, by the status of the node's answer: the web's `WriteFailureKind`. `unreachable` is no answer at all.
public enum WriteFailureKind: Equatable, Sendable {
    case unreachable, refused, forbidden, gone, tooLarge, busy, notAccepted, couldNotAnswer

    /// 400 and 409 are the node refusing this write for a reason that is the content (a limit passed, a change already held); 429 is a rate limit; 408, 425 and 5xx are the
    /// node not taking it in time or at all; any other 4xx is a refusal with no reason to show.
    public init(status: Int?) {
        switch status {
        case nil: self = .unreachable
        case 400, 409: self = .refused
        case 403: self = .forbidden
        case 404: self = .gone
        case 413: self = .tooLarge
        case 429: self = .busy
        case let status? where (401..<500).contains(status) && status != 408 && status != 425: self = .notAccepted
        default: self = .couldNotAnswer
        }
    }
}

/// What a failed write says of what happened, in the web's words, from the status of the node's answer and the reason it gave (`writeTail` of the web's `api/writeFailure.ts`).
/// The reason is shown only for a 400 and a 409, where it is the content; a refusal that came with none says that it was not accepted.
public enum WriteFailure {
    /// The longest reason of the node a line shows, counting the ellipsis, by code point as the node counts.
    static let longestReason = 200

    public static func tail(status: Int?, reason: String?) -> String {
        switch WriteFailureKind(status: status) {
        case .unreachable: Ja.Failure.Write.unreachable
        case .refused: refusal(quotableReason(reason))
        case .forbidden: Ja.Failure.Write.forbidden
        case .gone: Ja.Failure.Write.gone
        case .tooLarge: Ja.Failure.Write.tooLarge
        case .busy: Ja.Failure.Write.busy
        case .notAccepted: Ja.Failure.Write.notAccepted
        case .couldNotAnswer: Ja.Failure.Write.couldNotAnswer
        }
    }

    private static func refusal(_ shown: String) -> String {
        shown.isEmpty ? Ja.Failure.Write.notAccepted : Ja.Failure.Write.refused(shown)
    }

    /// What a failed write says of what happened: by the node's answer when there was one, by not reaching it when the request did not get out, and as it is for what the app
    /// itself stopped (a refusal before anything was asked, a key that did not sign), which is a sentence of the app's in the person's language.
    @MainActor
    public static func tail(of error: Error) -> String {
        switch error {
        case NodeError.http(let status, let message): tail(status: status, reason: message)
        case NodeError.busy(let status, let message, _): tail(status: status, reason: message)
        case is URLError: tail(status: nil, reason: nil)
        default: DeskStore.reason(error)
        }
    }

    /// The node's reason as it is quoted: the quotation marks taken out (a reason that held a closing one would end the quotation early, and the rest would read as ours), the
    /// spaces around it too (so that a reason of spaces is none), hidden characters made visible, cut with an ellipsis when it is longer than a line should be; nothing is left
    /// for a reason that was only marks and spaces. Every quotation mark of Unicode but the two apostrophes (U+0027, U+2019), and the double primes U+2033 and U+02EE.
    static func quotableReason(_ reason: String?) -> String {
        let unquoted = String(String.UnicodeScalarView((reason ?? "" /* stand-in-ok(optional): a refusal may come with no reason, and then it says only that it was not accepted */).unicodeScalars.filter { !isQuotationMark($0) }))
        let trimmed = unquoted.trimmingCharacters(in: .whitespacesAndNewlines.union(CharacterSet(charactersIn: "\u{FEFF}")))
        let scalars = Array(NodeLabel.shown(trimmed).unicodeScalars)
        guard scalars.count > longestReason else { return String(String.UnicodeScalarView(scalars)) }
        let cut = String(String.UnicodeScalarView(scalars.prefix(longestReason - 1)))
        return cut.trimmingCharacters(in: .whitespacesAndNewlines) + "…"
    }

    private static func isQuotationMark(_ scalar: Unicode.Scalar) -> Bool {
        switch scalar.value {
        case 0x27, 0x2019: false
        case 0x2033, 0x2EE: true
        default: scalar.properties.isQuotationMark
        }
    }
}
