import AgencyAPI
import Testing

@testable import AgencyModel

/// What the node's answers to a token it cannot check come to for a kept decision and for a read (`docs/protocol.md`, "Who is let in").
@Suite("A sign-in the node cannot check")
struct SignInAgainFailureTests {
    private let keysCannotBeRead = "the sign-in provider's keys cannot be read now; try again in a moment"

    @Test("the sign-in that ended keeps a decision and drops nothing, and another 401 of an envelope is still a refusal")
    func decisions() {
        #expect(SendFailure.of(NodeError.sessionExpired) == .signInEnded, "what `NodeClient` makes of the node's sentence")
        #expect(SendFailure.of(NodeError.http(status: 401, message: NodeClient.signInAgainMessage)) == .signInEnded, "the node's sentence, if it reaches a kept decision as it came")
        #expect(SendFailure.of(NodeError.http(status: 401, message: "device is not the account's")) == .final(reason: "device is not the account's"))
    }

    @Test("the node's 503 for keys it cannot read yet is a try again, for a kept decision and for a read")
    func keysNotReadable() {
        let error = NodeError.http(status: 503, message: keysCannotBeRead)
        #expect(SendFailure.of(error) == .retry(reason: keysCannotBeRead))
        #expect(RetryPolicy.isRetryable(error))
    }
}
