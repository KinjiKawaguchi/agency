import AgencyProtocol
import Foundation

/// A message to an agent signed by one of the owner's devices, as the node takes it.
public struct SignedMessage: Codable, Sendable, Equatable {
    public let message: MessageBody
    /// The id of the signing device.
    public let signer: String
    /// The signature in standard base64.
    public let signature: String

    public init(message: MessageBody, signer: String, signature: String) {
        self.message = message
        self.signer = signer
        self.signature = signature
    }

    var json: JSONValue {
        .object([.init("message", .object([.init("body", message.json), .init("signer", .string(signer)), .init("signature", .string(signature))]))])
    }
}

/// A decision to send: the signed envelope and the notes the decision log keeps.
public struct SignedDecision: Sendable {
    public let envelope: DecisionEnvelope
    /// The id of the signing device.
    public let signer: String
    /// The signature in standard base64.
    public let signature: String
    /// The request's title and the label of the chosen option, for people to read in the log (at most 200 characters each).
    public let title: String?
    public let choiceLabel: String?

    public init(envelope: DecisionEnvelope, signer: String, signature: String, title: String? = nil, choiceLabel: String? = nil) {
        self.envelope = envelope
        self.signer = signer
        self.signature = signature
        self.title = title
        self.choiceLabel = choiceLabel
    }

    var json: JSONValue {
        .object([
            .init("envelope", .object([
                .init("body", envelope.json), .init("signer", .string(signer)), .init("signature", .string(signature)),
            ])),
            .init("title", title.map(JSONValue.string) ?? .null),
            .init("choiceLabel", choiceLabel.map(JSONValue.string) ?? .null),
        ])
    }
}

/// The client of the home node's Client API.
///
/// What the app does when the node says to sign in again (`NodeClient.signInAgainMessage`).
public struct SignInAgain: Sendable {
    /// Runs the Access sign-in again, once for every request that waits for it, and says whether it made a new token.
    public let renew: @Sendable () async -> Bool
    /// The node refused the token a sign-in has just made as well (a provider that changed its key, which the node has not fetched yet): the app forgets the token and asks
    /// the owner for the next sign-in, and opens none by itself.
    public let renewedTokenRefused: @Sendable (_ token: String) async -> Void

    public init(renew: @escaping @Sendable () async -> Bool, renewedTokenRefused: @escaping @Sendable (_ token: String) async -> Void) {
        self.renew = renew
        self.renewedTokenRefused = renewedTokenRefused
    }
}

/// Every request carries the Access token as `cf-access-token`. A write also carries the write token
/// from `GET /api/session`, fetched on first use and once more when the node says it is stale
/// (it changes when the node restarts). The client keeps the difference between the node's clock and
/// this phone's, so a signed envelope's time is the node's.
public actor NodeClient {
    public static let accessHeader = "cf-access-token"
    public static let writeHeader = "x-agency-token"
    public static let clientHeader = "x-agency-client"
    /// What the node says when the write token is not the one it holds now. Any other 403 (the signed-in
    /// person is not the owner, say) is an answer and is not sent again.
    static let staleWriteTokenMessage = "missing or wrong write token"
    /// What a node that gives no refusal code says to a sign-in made with a key its provider does not publish (a 401, `docs/protocol.md`, "Who is let in"): the token the
    /// app holds cannot be checked any more, and sending it again will not change that. A node with codes says it by `signInAgainCode` (`asksToSignInAgain`); any other
    /// 401 is an answer (on an envelope, that the signing device is not the account's).
    public static let signInAgainMessage = "sign in again: this sign-in was made with a key the provider does not publish"
    /// The code of every 401 that asks for a sign-in (`docs/protocol.md`, "Refusals"): a token the node cannot verify, whatever the reason. The two other 401 codes
    /// (`deviceNotListed`, `signatureDoesNotMatch`) are answers that a sign-in does not change.
    static let signInAgainCode = "signInAgain"
    /// What the client says for a conversation key it never asked the node about. It is the client's own sentence, so the screens that show a reason know it
    /// (`DeskStore.reason`) and word it themselves; the status stays 404, as the node's would be.
    public static let noSuchConversationMessage = "No such conversation."

    private let transport: any HTTPTransport
    private let accessToken: @Sendable () async -> String?
    /// Who runs the sign-in again when the node says to (`signInAgainMessage`); `nil` for a client with no one to ask (a background one): it then reads the answer as a
    /// sign-in that ended.
    private let signInAgain: SignInAgain?
    private let clock: @Sendable () -> Date
    /// The `x-agency-client` header's value, sent on every call; `nil` sends none.
    private let clientIdentity: String?
    private var writeToken: String?
    private var clockOffset: TimeInterval = 0

    /// - Parameters:
    ///   - accessToken: the current Access token's value, or `nil` when the owner is not signed in or it has expired.
    ///   - signInAgain: runs the sign-in again when the node says so; the request is then sent once more with the new token.
    ///   - clock: this phone's clock, a parameter so tests can fix it.
    ///   - clientIdentity: what the app says of itself on every call (`ClientIdentity.current()`): its platform, version and build.
    public init(
        transport: any HTTPTransport,
        accessToken: @escaping @Sendable () async -> String?,
        signInAgain: SignInAgain? = nil,
        clock: @escaping @Sendable () -> Date = Date.init,
        clientIdentity: String? = nil
    ) {
        self.transport = transport
        self.accessToken = accessToken
        self.signInAgain = signInAgain
        self.clock = clock
        self.clientIdentity = clientIdentity
    }

    /// The header every call to the node carries besides its own, when the app has an identity to tell.
    private func identified(_ request: HTTPRequest) -> HTTPRequest {
        var request = request
        if let clientIdentity { request.headers[Self.clientHeader] = clientIdentity }
        return request
    }

    // MARK: Reads

    public func me() async throws -> Me {
        try await get("/api/me")
    }

    public func teamSnapshot(org: String, team: String) async throws -> TeamSnapshot {
        try await get("/api/orgs/\(Self.segment(org))/teams/\(Self.segment(team))/view")
    }

    /// The team's token use over the last `days` days. A team whose runtime does not report usage answers 404.
    public func usage(org: String, team: String, days: Int) async throws -> TokenUsage {
        try await get("/api/orgs/\(Self.segment(org))/teams/\(Self.segment(team))/usage?days=\(days)")
    }

    /// How fast each team of an org ships over the last `days` days (1 to 90). A node that does not serve it answers 404.
    public func evaluation(org: String, days: Int) async throws -> Evaluation {
        try await get("/api/orgs/\(Self.segment(org))/evaluation?days=\(days)")
    }

    /// The node's own response times over the last `days` days (1 to 30). Owner only: anyone else is told 403, and a node that does
    /// not measure 404. `hourBuckets` asks for the buckets of each hour too (`hourBuckets=1`), so that the hours of several series can be
    /// added and the percentile of their whole read: only for a range with hours (up to 7 days), which is what the trend draws from.
    public func metrics(days: Int, hourBuckets: Bool = false) async throws -> Metrics {
        try await get("/api/metrics?days=\(days)" + (hourBuckets ? "&hourBuckets=1" : ""))
    }

    /// How this week's spend stands against the weekly budget of every unit of an org, and what each unit has given to the units below it, as the node works it out. A node that does
    /// not list `unitBudgets` answers 404; an answerer of the org is told 403.
    public func unitBudgets(org: String) async throws -> UnitBudgets {
        try await get("/api/orgs/\(Self.segment(org))/budget")
    }

    /// How far each project of an org moved in the last 24 hours, in the windows the node counted. Owner only (403 for anyone else); a node that does not list `projectProgress` answers 404.
    public func projectsProgress(org: String) async throws -> ProjectsProgress {
        try await get("/api/orgs/\(Self.segment(org))/progress/projects")
    }

    /// Which version of the org's definition each node holds against the newest, and how far each of its teams is. Owner only (403 for anyone else); a node that does not list `convergence` answers 404.
    public func orgConvergence(org: String) async throws -> OrgConvergence {
        try await get("/api/orgs/\(Self.segment(org))/convergence")
    }

    /// Asks the org's root key to set the weekly budget of a unit, in whole US dollars. Owner only, on the node that holds the root key: 403 for anyone else, 404 for an org or a unit
    /// the definition does not name, 400 for a budget above the most, 409 with the reason for a state the change cannot take. A node without `unitBudgetChanges` answers 404.
    public func setUnitBudget(org: String, unit: String, weeklyBudgetUsd: Int) async throws -> UnitBudgetChangeAnswer {
        let body = Data(try CanonicalJSON.encode(.object([.init("weeklyBudgetUsd", .integer(weeklyBudgetUsd))])).utf8)
        let answer: UnitBudgetChangeAnswer = try await write("POST", "/api/orgs/\(Self.segment(org))/units/\(Self.segment(unit))/budget", body: body)
        return try answer.checked(org: org, unit: unit)
    }

    /// Asks the org's root key to take the weekly budget of a unit away. Refused as `setUnitBudget` is.
    public func clearUnitBudget(org: String, unit: String) async throws -> UnitBudgetChangeAnswer {
        let body = Data(try CanonicalJSON.encode(.object([])).utf8)
        let answer: UnitBudgetChangeAnswer = try await write("POST", "/api/orgs/\(Self.segment(org))/units/\(Self.segment(unit))/budget/clear", body: body)
        return try answer.checked(org: org, unit: unit)
    }

    /// The funding of every node the account works on, the home node first. Owner only: 403 for anyone else; a node without it answers 404.
    public func fundingOverview() async throws -> FundingOverview {
        try await get("/api/funding")
    }

    /// The funding of every node and the thresholds of the home node's sources, from the org's progress answer (the rest of it is not read). Owner only, as `fundingOverview`; a node that
    /// does not list `orgProgress` answers 404.
    public func orgFunding(org: String) async throws -> OrgFunding {
        try await get("/api/orgs/\(Self.segment(org))/progress?days=7")
    }

    /// Where this week's spend of a team stands against its plan's weekly budget, as the node works it out. A node without the capability
    /// `budget` answers 404; an answerer of the org is told 403.
    public func budget(org: String, team: String) async throws -> BudgetStatus {
        try await get("/api/orgs/\(Self.segment(org))/teams/\(Self.segment(team))/budget")
    }

    /// Tells the node what this app observed of its own calls (`POST /api/telemetry`, "Metrics" in `docs/protocol.md`). Owner only: anyone else
    /// is told 403, and a node without the route 404 (405 for one that has the path and not the method).
    public func reportTelemetry(_ report: TelemetryReport) async throws -> TelemetryAnswer {
        try await write("POST", "/api/telemetry", body: try report.body)
    }

    /// Hands the node what MetricKit gave this app of its crashes and hangs (`POST /api/diagnostics`, "Diagnostics" in `docs/protocol.md`). Owner only: anyone
    /// else is told 403, and a node without the route 404 (405 for one that has the path and not the method). A report the node cannot read is 400, one over
    /// 64 KiB is 413, and one that would pass a cap of the node is 429 with `Retry-After`.
    public func reportDiagnostics(_ report: DiagnosticReport) async throws -> DiagnosticAnswer {
        try await write("POST", "/api/diagnostics", body: try report.body)
    }

    /// Where each team of an org spent its tokens over the last `days` days (1 to 90), by work type.
    public func effort(org: String, days: Int) async throws -> Effort {
        try await get("/api/orgs/\(Self.segment(org))/effort?days=\(days)")
    }

    /// The numbers the owner keeps for what the org measures over the last `days` days (1 to 90). Owner only: anyone else
    /// gets 403, and a client then shows nothing of it.
    public func outcomes(org: String, days: Int) async throws -> Outcomes {
        try await get("/api/orgs/\(Self.segment(org))/outcomes?days=\(days)")
    }

    /// How each KPI an aim of the org names stood around the day its epic shipped. Owner only, like `outcomes`.
    public func readings(org: String) async throws -> Readings {
        try await get("/api/orgs/\(Self.segment(org))/outcomes/readings")
    }

    /// What the org intends for each of its teams, from its definition. A team without a valid plan has none here.
    public func orgPlans(org: String) async throws -> OrgPlans {
        try await get("/api/orgs/\(Self.segment(org))")
    }

    /// The org's chart of people and agents in units, as the node works it out. A node without the capability `orgChart` answers 404.
    public func orgChart(org: String) async throws -> OrgChartAnswer {
        try await get("/api/orgs/\(Self.segment(org))/chart")
    }

    /// The owner's tickets of an org: every team's epics with their children and its tickets in no epic, and the teams that have none here.
    /// The owner's alone (403 for anyone else, 404 for an org that is not theirs); a node without the capability `tickets` answers 404.
    public func orgTickets(org: String) async throws -> OrgTicketsAnswer {
        try await get("/api/orgs/\(Self.segment(org))/tickets")
    }

    /// What moved in a team after `since`, oldest first, at most `limit` events (1 to 500; the node's own 200 when left out). A team whose runtime does not report activity answers 404, a
    /// team's answerer 403, and an answer the node could not check, or a team's node it could not reach, 503. `truncated` in the answer says `limit` cut the list.
    public func activity(org: String, team: String, since: Date, limit: Int? = nil) async throws -> Activity {
        let query = "since=\(Timestamp.string(from: since))" + (limit.map { "&limit=\($0)" } ?? "")
        return try await get("/api/orgs/\(Self.segment(org))/teams/\(Self.segment(team))/activity?\(query)")
    }

    /// The agents the account may talk to, and the teams whose agents the node could not read. The team's owner's alone (403 for anyone else);
    /// a node without the capability `agentMessages` answers 404.
    public func conversations() async throws -> ConversationList {
        try await get("/api/conversations")
    }

    /// The conversations that hold the words (capability `conversationSearch`): the list, with only the agents that match, each with its `hit`. The words go in the body and
    /// nowhere else: a URL is logged by the proxy and the access service on the way. 1 to 100 characters; 403 for anyone but the owner, 404 for a node that has no search.
    public func searchConversations(_ words: String) async throws -> ConversationList {
        let body = Data(try CanonicalJSON.encode(.object([.init("q", .string(words))])).utf8)
        return try await write("POST", "/api/conversations/search", body: body)
    }

    /// Moves the account's read mark of a conversation to the entry (capability `conversationUnread`) and answers the replies left after it. 403 for anyone but the owner, 404 for
    /// an entry the conversation does not hold. A target a path could resolve is never made into a request.
    public func markConversationRead(org: String, team: String, talkWith: String, through entry: String) async throws -> ReadMarked {
        guard MessageBody.isTalkWith(talkWith) else { throw NodeError.http(status: 404, message: Self.noSuchConversationMessage) }
        let body = Data(try CanonicalJSON.encode(.object([.init("through", .string(entry))])).utf8)
        return try await write("POST", "/api/orgs/\(Self.segment(org))/teams/\(Self.segment(team))/conversations/\(Self.segment(talkWith))/read", body: body)
    }

    /// One conversation with an agent, `talkWith` being the target the list gave. 403 for anyone but the team's owner, 404 for an agent the team does not
    /// offer. A target a path could resolve (`.`, `..`) is never made into a request: the node has no such conversation.
    public func conversation(org: String, team: String, talkWith: String) async throws -> ConversationAnswer {
        guard MessageBody.isTalkWith(talkWith) else { throw NodeError.http(status: 404, message: Self.noSuchConversationMessage) }
        return try await get("/api/orgs/\(Self.segment(org))/teams/\(Self.segment(team))/conversations/\(Self.segment(talkWith))")
    }

    /// The org's people and the accounts that only run teams: the owner's alone (403 for anyone else, 404 from a node that does not serve it).
    public func orgPeople(org: String) async throws -> OrgPeopleAnswer {
        try await get("/api/orgs/\(Self.segment(org))/members")
    }

    /// The versions of the org this node keeps, oldest first, after the version `after` (none: from the first), as many as the node's own limit allows: the owner's alone (403 for anyone
    /// else, 404 from a node that does not serve it).
    public func orgHistory(org: String, after: Int? = nil) async throws -> OrgHistoryAnswer {
        try await get("/api/orgs/\(Self.segment(org))/history" + (after.map { "?after=\($0)" } ?? ""))
    }

    /// The org's definition: its departments, members and the teams placed in them.
    public func orgDefinition(org: String) async throws -> OrgDefinition {
        try await get("/api/orgs/\(Self.segment(org))")
    }

    public func decisions(limit: Int = 50) async throws -> DecisionLog {
        try await get("/api/decisions?limit=\(limit)")
    }

    /// One decision, with the request it answered when the node kept it.
    public func decision(id: String) async throws -> DecisionEntry {
        try await get("/api/decisions/\(Self.segment(id))")
    }

    public func devices() async throws -> DeviceList {
        try await get("/api/devices")
    }

    /// The terms of approving a held change: the change as the root's node holds it, and the version it would follow (`docs/protocol.md`, "An approval of a held change").
    public func heldApprovalTerms(org: String, id: String) async throws -> HeldApprovalTerms {
        try await get("/api/orgs/\(Self.segment(org))/root-changes/\(Self.segment(id))/approval")
    }

    /// The node's time now, from the offset the last session call measured.
    public func nodeNow() -> Date {
        clock().addingTimeInterval(clockOffset)
    }

    // MARK: Writes

    /// Sends a signed decision. The envelope's time must come from `nodeNow()`.
    public func submit(_ decision: SignedDecision, org: String, team: String) async throws -> DecisionResult {
        let body = Data(try CanonicalJSON.encode(decision.json).utf8)
        return try await write("POST", "/api/orgs/\(Self.segment(org))/teams/\(Self.segment(team))/envelopes", body: body)
    }

    /// Sends a message to an agent, signed by one of this person's devices: the node keeps it (202 `queued`) and carries it on; the same signed message again is
    /// safe (202 `queued`, or 200 `delivered` once the team took it). The message's time must come from `nodeNow()`: it is good for an hour.
    public func submit(_ message: SignedMessage, org: String, team: String) async throws -> MessageResult {
        let body = Data(try CanonicalJSON.encode(message.json).utf8)
        return try await write("POST", "/api/orgs/\(Self.segment(org))/teams/\(Self.segment(team))/messages", body: body)
    }

    /// Asks the node to add this device. `label` is 1 to 80 characters. The answer carries the pairing
    /// code to show; an existing device (or the node's terminal) adds it after the person compares codes.
    /// `custody` says where the key is kept; it is left out when `nil`, and only a node that lists `deviceCustody` takes it.
    public func requestDevice(label: String, publicKey: String, custody: Custody? = nil) async throws -> DeviceRequest {
        var members: [JSONValue.Member] = [.init("label", .string(label)), .init("publicKey", .string(publicKey))]
        if let custody { members.append(.init("custody", .string(custody.rawValue))) }
        let body = Data(try CanonicalJSON.encode(.object(members)).utf8)
        return try await write("POST", "/api/devices/requests", body: body)
    }

    /// Sends a device change signed by one of this person's devices. The change's time must come from `nodeNow()`.
    public func submitDeviceChange(_ change: SignedDeviceChange) async throws -> DeviceChangeResult {
        let body = Data(try CanonicalJSON.encode(change.json).utf8)
        return try await write("POST", "/api/devices/changes", body: body)
    }

    /// Sends an approval of a held change signed by one of the owner's devices: the root's node signs the change on it. The approval's times must come from `nodeNow()`.
    public func approveHeld(_ approval: SignedHeldApproval) async throws -> HeldApproved {
        let body = Data(try CanonicalJSON.encode(approval.json).utf8)
        return try await write("POST", "/api/orgs/\(Self.segment(approval.approval.org))/root-changes/\(Self.segment(approval.approval.handle))/approve", body: body)
    }

    /// Sends the approval of an account's first device in an org, signed by a hardware device the person has in another org of this node, which signs the add with
    /// the account key (`docs/protocol.md`, "A first device, from another org's device"). The change's time must come from `nodeNow()`.
    public func submitFirstDeviceChange(_ change: SignedDeviceChange) async throws -> DeviceChangeResult {
        let body = Data(try CanonicalJSON.encode(change.json).utf8)
        return try await write("POST", "/api/devices/first", body: body)
    }

    /// Fetches the write token and the node's time (the clock offset is kept for `nodeNow()`).
    @discardableResult
    public func refreshSession() async throws -> Session {
        let session: Session = try await get("/api/session")
        writeToken = session.writeToken
        clockOffset = session.now.date.timeIntervalSince(clock())
        return session
    }

    /// What the node says of itself: the capabilities the app decides by (`GET /api/about`).
    public func about() async throws -> About {
        try await get("/api/about")
    }

    /// Tells the node this phone's push token (`PushTokenInput`). Registering a known token updates it.
    /// `environment` is `production` or `sandbox`, as the app was signed; `label` is 1 to 80 characters.
    /// `events` names the kinds the token wants (`request`, `device`, `decision`); without it the node sends
    /// requests only, and an empty list means none. `device` is the id of this phone as one of the account's devices, so that the node
    /// drops the registration when the device is removed; only a node that lists `pushDevice` takes it (any other answers 400 for the
    /// unknown field), and only a current device of the account (400 otherwise).
    @discardableResult
    public func registerPushToken(
        token: String, environment: String, label: String, events: [String]? = nil, device: String? = nil
    ) async throws -> RegisteredPushToken {
        var members: [JSONValue.Member] = [
            .init("token", .string(token)), .init("environment", .string(environment)), .init("label", .string(label)),
        ]
        if let events { members.append(.init("events", .array(events.map { .string($0) }))) }
        if let device { members.append(.init("device", .string(device))) }
        let body = Data(try CanonicalJSON.encode(.object(members)).utf8)
        return try await write("POST", "/api/push/tokens", body: body)
    }

    /// Enters one number of a KPI for a day (`POST /api/orgs/<org>/outcomes/observations`): owner only, with the write token. A second
    /// number for the same KPI and day replaces the first in every reading, and the first stays in the history. The node sets who
    /// entered it and when. The body is plain JSON, not canonical JSON: that has integers only, and a number here is a decimal.
    @discardableResult
    public func enterNumber(org: String, input: ObservationInput) async throws -> KpiObservation {
        let body = try JSONEncoder().encode(input)
        return try await write("POST", "/api/orgs/\(Self.segment(org))/outcomes/observations", body: body)
    }

    /// Every number entered for a KPI, newest first, the ones a later entry replaced included (`GET .../outcomes/observations`; owner
    /// only). `limit` is 1 to 500.
    public func numberHistory(org: String, kpi: String, limit: Int = 100) async throws -> [KpiObservation] {
        try await get("/api/orgs/\(Self.segment(org))/outcomes/observations?kpi=\(Self.segment(kpi))&limit=\(limit)")
    }

    /// The owner's registered push tokens, each shortened to its last 8 characters, with when APNs last took a notice for it and when it
    /// last did not (`GET /api/push/tokens`).
    public func pushTokens() async throws -> [RegisteredPushToken] {
        let list: PushTokenList = try await get("/api/push/tokens")
        return list.tokens
    }

    /// Tells the node to stop sending to this push token (`DELETE /api/push/tokens/<token>`; the node answers 204, also for a
    /// token it does not know).
    public func unregisterPushToken(_ token: String) async throws {
        _ = try await writeResponse("DELETE", "/api/push/tokens/\(Self.segment(token))", body: nil)
    }

    /// What the node says in a refusal, shown with its hidden characters as `?` (it can name a label or a title): this is what an alert reads.
    /// Whether a 401 asks for a sign-in: by its code, or, from an older node that gives no code, by the one sentence that did.
    static func asksToSignInAgain(_ response: HTTPResponse) -> Bool {
        guard let body = try? JSONDecoder().decode(ErrorBody.self, from: response.body) else { return false }
        guard let code = body.code else { return NodeLabel.shownText(body.error) == signInAgainMessage }
        return code == signInAgainCode
    }

    private static func refusalCode(_ response: HTTPResponse) -> String? {
        (try? JSONDecoder().decode(ErrorBody.self, from: response.body))?.code
    }

    private static func refusalText(_ response: HTTPResponse) -> String? {
        (try? JSONDecoder().decode(ErrorBody.self, from: response.body).error).flatMap { $0 }.map(NodeLabel.shownText)
    }

    /// The Access token a sign-in made for `code`, given the verifier whose SHA-256 the sign-in was started with
    /// (`POST /app/redeem`). It needs no Access token and no write token: the app has none yet, which is what it asks
    /// for, and the node admits the code and the verifier. A refusal is the same for every cause (`NodeError.http`
    /// with status 400), a limit is 429, and a redirect means the node's Access policy does not let this route through.
    public func redeemSignIn(code: String, verifier: String) async throws -> String {
        let body = Data(try CanonicalJSON.encode(.object([.init("code", .string(code)), .init("verifier", .string(verifier))])).utf8)
        var request = HTTPRequest(method: "POST", path: "/app/redeem", body: body)
        request.headers["content-type"] = "application/json"
        let response = try await transport.send(identified(request))
        switch response.status {
        case 200..<300:
            return (try decode(response) as SignInToken).token
        case 300..<400:
            throw NodeError.http(status: response.status, message: "the node's Access policy does not let the sign-in exchange through")
        default:
            throw NodeError.http(status: response.status, message: Self.refusalText(response))
        }
    }

    // MARK: Plumbing

    /// One path segment, escaped so that an id from the node can never add a segment or a query.
    static func segment(_ id: String) -> String {
        id.addingPercentEncoding(withAllowedCharacters: CharacterSet(charactersIn: "abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789-._~")) ?? ""
    }

    func get<Answer: Decodable>(_ path: String) async throws -> Answer {
        try decode(try await send(HTTPRequest(method: "GET", path: path)))
    }

    /// - Parameter codedStatuses: the statuses whose refusal is thrown as `CodedRefusal` when the node gives it a code, for a write whose words are chosen by that code.
    func write<Answer: Decodable>(_ method: String, _ path: String, body: Data?, codedStatuses: Set<Int> = []) async throws -> Answer {
        try decode(try await writeResponse(method, path, body: body, codedStatuses: codedStatuses))
    }

    /// A write with the write token, made again once with a fresh one when the node says the token is stale.
    func writeResponse(_ method: String, _ path: String, body: Data?, codedStatuses: Set<Int> = []) async throws -> HTTPResponse {
        if writeToken == nil { try await refreshSession() }
        do {
            return try await send(HTTPRequest(method: method, path: path, body: body), codedStatuses: codedStatuses)
        } catch NodeError.http(let status, let message) where status == 403 && message == Self.staleWriteTokenMessage {
            try await refreshSession()
            return try await send(HTTPRequest(method: method, path: path, body: body), codedStatuses: codedStatuses)
        }
    }

    private func send(_ original: HTTPRequest, codedStatuses: Set<Int> = [], hasSignedInAgain: Bool = false) async throws -> HTTPResponse {
        guard let token = await accessToken() else { throw NodeError.notSignedIn }
        var request = original
        request.headers[Self.accessHeader] = token
        if request.method != "GET" {
            request.headers["content-type"] = "application/json"
            request.headers[Self.writeHeader] = writeToken
        }
        let response = try await transport.send(identified(request))
        switch response.status {
        case 300..<400:
            throw NodeError.sessionExpired
        case 200..<300:
            return response
        case 401 where Self.asksToSignInAgain(response):
            // The token cannot be checked by the node any more. The sign-in runs again, and the request goes once more with the new token. The sign-in has ended, as when
            // Access redirects, when there is no one to run it, when it makes no token, and when the node refuses the new token too (the app is then told, so that nothing
            // opens the sign-in again by itself until the owner asks).
            guard let signInAgain else { throw NodeError.sessionExpired }
            if hasSignedInAgain {
                await signInAgain.renewedTokenRefused(token)
                throw NodeError.sessionExpired
            }
            // A token made since this request left is not the one refused: it goes again with that, with no sign-in of its own.
            if let current = await accessToken(), current != token { return try await send(original, codedStatuses: codedStatuses, hasSignedInAgain: true) }
            guard await signInAgain.renew() else { throw NodeError.sessionExpired }
            return try await send(original, codedStatuses: codedStatuses, hasSignedInAgain: true)
        default:
            if codedStatuses.contains(response.status), let code = Self.refusalCode(response) { throw CodedRefusal(status: response.status, code: code) }
            throw Self.failure(response, isWrite: request.method != "GET")
        }
    }

    /// The error a failed answer comes to. A write that failed in a way another try may mend, and that said how long to wait, carries the wait:
    /// the apps' kept decisions are sent again after it. A read is asked again by `RetryPolicy`, whatever the node says, so it carries none.
    static func failure(_ response: HTTPResponse, isWrite: Bool) -> NodeError {
        let message = refusalText(response)
        guard isWrite, NodeError.isBusy(status: response.status), let wait = retryAfter(response) else {
            return .http(status: response.status, message: message)
        }
        return .busy(status: response.status, message: message, retryAfter: wait)
    }

    /// `Retry-After` as whole seconds. A date, a sign, a fraction or nothing is no wait: the node's own backoff stands.
    static func retryAfter(_ response: HTTPResponse) -> TimeInterval? {
        guard let raw = response.headers["retry-after"], !raw.isEmpty, raw.utf8.allSatisfy({ (48...57).contains($0) }) else { return nil }
        return TimeInterval(raw)
    }

    private func decode<Answer: Decodable>(_ response: HTTPResponse) throws -> Answer {
        do {
            return try JSONDecoder().decode(Answer.self, from: response.body)
        } catch {
            throw NodeError.unreadable("\(error)")
        }
    }
}

private struct SignInToken: Decodable {
    let token: String
}
