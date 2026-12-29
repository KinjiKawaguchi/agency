@testable import AgencyAPI
import AgencyProtocol
import Foundation

/// What a case of one type came to. A trap is none of these: it ends the run, and `WireFuzzTests` says how to find the case then.
enum Outcome: Equatable {
    case value
    case refused
    /// The same bytes gave two different values, or a value and an error.
    case unstable
}

/// One type the app decodes from what a node sends, with the fixtures that are a good answer for it (named under `testdata/`, without `.json`).
struct WireType: Sendable {
    let name: String
    let fixtures: [String]
    let decode: @Sendable (Data) -> Outcome

    init<Decoded: Decodable & Equatable>(_ type: Decoded.Type, fixtures: [String]) {
        name = String(describing: type)
        self.fixtures = fixtures
        decode = { data in
            let first = try? JSONDecoder().decode(Decoded.self, from: data)
            let second = try? JSONDecoder().decode(Decoded.self, from: data)
            guard first == second else { return .unstable }
            return first == nil ? .refused : .value
        }
    }

    /// A type that is not `Equatable` (the error body): a value or an error, with no check that the same bytes give the same value.
    init<Decoded: Decodable>(_ type: Decoded.Type, fixtures: [String]) {
        name = String(describing: type)
        self.fixtures = fixtures
        decode = { data in (try? JSONDecoder().decode(Decoded.self, from: data)) == nil ? .refused : .value }
    }

    /// An org definition that states a plan, as `testdata/` has none: the shares of a team's effort and its budget for a week.
    static let orgWithPlan = #"{"org":"acme","teams":[{"id":"other"},{"id":"app","plan":{"allocation":{"newFeature":50,"improvement":20,"maintenance":20,"debt":10,"incident":0},"weeklyBudgetUsd":140}}]}"#

    /// The terms of approving a held change, as `testdata/vectors.json` (`heldApproval`) has them.
    static let heldApprovalTerms = #"{"org":"acme","root":"6kpsY+KcUgq+9VB7Ey7F+ZVHdq6+vnuSQh7qaRRG0iw=","account":"alice","after":2,"afterDigest":"3fd9a0763d89edfa9ac815d197c32956149d5aac51f2717a39be61970027e6db","custody":"browser","change":{"id":"q3K9","org":"acme","kind":"clearTarget","member":"alice","unit":"app","kpi":"activation","what":"take the target off","receivedAt":"2026-12-17T12:00:00Z"}}"#

    /// Every type a `NodeClient` call answers with, and the types a node's answer is read through that the client does not name (the error body, the explanation a request carries).
    /// A type with no fixture is fed random and mutated JSON from the names of the others.
    static let all: [WireType] = [
        WireType(Me.self, fixtures: ["client/me", "client/me-funding", "client/me-hides-titles", "client/me-home-nodes", "client/me-member", "client/me-root-changes"]),
        WireType(TeamSnapshot.self, fixtures: ["client/team-snapshot-local", "client/team-snapshot-replica"]),
        WireType(TeamView.self, fixtures: ["teamview.sample"]),
        WireType(TokenUsage.self, fixtures: ["client/usage", "tokenusage.sample"]),
        WireType(Evaluation.self, fixtures: ["client/evaluation", "evaluation.sample"]),
        WireType(Metrics.self, fixtures: ["metrics.sample"]),
        WireType(BudgetStatus.self, fixtures: ["budget.sample"]),
        WireType(UnitBudgets.self, fixtures: ["unitbudgets.sample"]),
        WireType(TelemetryAnswer.self, fixtures: []),
        WireType(Effort.self, fixtures: ["effort.sample"]),
        WireType(Outcomes.self, fixtures: ["outcomes.sample"]),
        WireType(Readings.self, fixtures: ["readings.sample"]),
        WireType(OrgPlans.self, fixtures: ["client/org", "client/org-in-units", WireType.orgWithPlan]),
        WireType(OrgDefinition.self, fixtures: ["client/org", "client/org-in-units"]),
        WireType(OrgChartAnswer.self, fixtures: ["orgchart.sample", "client/org-chart", "client/org-chart-in-units"]),
        WireType(OrgTicketsAnswer.self, fixtures: ["client/tickets"]),
        WireType(TeamTickets.self, fixtures: ["tickets.sample"]),
        WireType(Activity.self, fixtures: ["client/activity", "activity.sample"]),
        WireType(Timelines.self, fixtures: ["timelines.sample"]),
        WireType(ConversationList.self, fixtures: ["conversation-list.sample"]),
        WireType(ConversationAnswer.self, fixtures: ["conversation.client.sample"]),
        WireType(DecisionLog.self, fixtures: ["client/decision-log", "client/decision-log-member"]),
        WireType(DecisionResult.self, fixtures: ["client/decision-result", "client/decision-result-kept", "client/decision-result-queued"]),
        WireType(MessageResult.self, fixtures: []),
        WireType(DeviceList.self, fixtures: ["client/device-list", "client/device-list-p256"]),
        WireType(DeviceRequest.self, fixtures: ["client/device-request"]),
        WireType(DeviceChangeResult.self, fixtures: ["client/device-change-result", "client/device-change-result-queued"]),
        WireType(HeldApprovalTerms.self, fixtures: [WireType.heldApprovalTerms]),
        WireType(HeldApproved.self, fixtures: [#"{"org":"acme","version":3}"#]),
        WireType(TalkCustodyAnswer.self, fixtures: [#"{"org":"acme","team":"dev","version":3}"#, #"{"pending":"h-1","message":"waits"}"#]),
        WireType(OrgPeopleAnswer.self, fixtures: ["client/org-members", "client/org-members-in-units"]),
        WireType(ClaimList.self, fixtures: [#"{"claims":[{"id":"acme.finance","org":"acme","seat":"finance","seatLabel":"Finance","deviceLabel":"Firefox","pairingCode":"1234-5678","redeemedAt":"2026-12-25T09:00:00Z","screenPrompt":"ready"}]}"#]),
        WireType(ClaimLink.self, fixtures: [#"{"link":"https://work.example.com/claim#c","email":"carol@example.com","localOnly":false}"#]),
        WireType(ClaimConfirmation.self, fixtures: [#"{"org":"acme","seat":"finance","version":3}"#, #"{"pending":"h-1","message":"waits"}"#]),
        WireType(Session.self, fixtures: ["client/session"]),
        WireType(About.self, fixtures: ["about.sample"]),
        WireType(RegisteredPushToken.self, fixtures: ["client/push-token"]),
        WireType(PushTokenList.self, fixtures: ["client/push-token-list"]),
        WireType(KpiObservation.self, fixtures: []),
        WireType([KpiObservation].self, fixtures: []),
        WireType(Request.self, fixtures: ["request-explanation.sample", "request-mock.sample", "request-mock-audio.sample"]),
        WireType(Explanation.self, fixtures: ["request-explanation.sample:explanation", "request-mock.sample:explanation", "request-mock-audio.sample:explanation"]),
        WireType(LenientExplanation.self, fixtures: ["request-explanation.sample:explanation", "request-mock.sample:explanation", "request-mock-audio.sample:explanation"]),
        WireType(ErrorBody.self, fixtures: ["client/error"]),
        WireType(MessageBody.self, fixtures: []),
    ]
}
