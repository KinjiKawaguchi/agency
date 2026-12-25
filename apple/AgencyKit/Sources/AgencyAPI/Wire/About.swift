import Foundation

/// What a node says of itself (`GET /api/about`): what the app decides by, its capabilities and the versions it serves. A reader ignores a
/// field it does not know, and a capability it does not know is just another name.
public struct About: Decodable, Equatable, Sendable {
    /// Features that came after the first release, by name. Strings, so that a name this app has never seen reads.
    public let capabilities: [String]
    /// The Client API versions the node serves; `nil` when it does not say, or says it in a form this app does not read. Such an answer has
    /// no range to compare with, so it is taken as compatible and never as a failure to read the capabilities.
    public let clientApi: ClientApiRange?
    /// For each platform (`ios`, `macos`), the oldest app version the node serves; `nil` while the node sets no floor.
    public let oldestApp: [String: String]?

    public init(capabilities: [String], clientApi: ClientApiRange? = nil, oldestApp: [String: String]? = nil) {
        self.capabilities = capabilities
        self.clientApi = clientApi
        self.oldestApp = oldestApp
    }

    private enum Keys: String, CodingKey { case capabilities, contracts, oldestApp }
    private enum ContractKeys: String, CodingKey { case clientApi }

    public init(from decoder: any Decoder) throws {
        let container = try decoder.container(keyedBy: Keys.self)
        capabilities = try container.decode([String].self, forKey: .capabilities)
        // What decides compatibility is read apart from the capabilities: a form this app does not know costs only the comparison.
        let contracts = try? container.nestedContainer(keyedBy: ContractKeys.self, forKey: .contracts)
        clientApi = try? contracts?.decode(ClientApiRange.self, forKey: .clientApi)
        // A floor of one platform that is not a text costs that platform's floor, not the others'.
        oldestApp = (try? container.decodeIfPresent([String: Lenient<String>].self, forKey: .oldestApp))?.compactMapValues(\.value)
    }

    /// Whether the node lists `capability`. A node that does not say is taken not to have it.
    public func has(_ capability: Capability) -> Bool {
        capabilities.contains(capability.rawValue)
    }

    /// The capabilities this app acts on.
    public enum Capability: String, Sendable {
        /// A push registration may name its device (`device`), and the node drops the registrations of a device that is removed.
        case pushDevice
        /// The node serves a team's weekly budget status (`GET /api/orgs/<org>/teams/<team>/budget`).
        case budget
        /// The node serves an org's chart of people and agents in units (`GET /api/orgs/<org>/chart`).
        case orgChart
        /// The node takes a message for an AI agent and sends a push when the agent replies (the push kind `reply`).
        case agentMessages
        /// A device request may state where its key is kept (`custody`), and the org definition lists it (`people[].devices[].custody`).
        case deviceCustody
        /// The node sends the push kind `teamNode` (a team's node that has not answered for 24 hours, and the same node answering again); an
        /// older node refuses it in `events` (400).
        case teamNodeNotices
        /// The node sends the push kind `unit` (an agent's unit key signed a version of an org the owner is the root of); an older node refuses it in `events` (400).
        case unitNotices
        /// The node tells the owner of a broken rule with the push kind `rule`; an older node refuses it in `events` (400), which refuses the whole registration.
        case ruleActions
        /// A request may carry an `explanation` (what a reader who knows nothing of the team needs to decide, as parts the app draws); `context` says the same as text.
        case richRequests
        /// The node adds an account's first device in an org for the approval of a hardware device it has in another org of the same node (`POST /api/devices/first`).
        case firstDeviceApproval
        /// The node serves the weekly budget of every unit and what each has given to the units below it (`GET /api/orgs/<org>/budget`).
        case unitBudgets
        /// The node takes a unit's budget set or taken away by the owner's app (`POST /api/orgs/<org>/units/<unit>/budget` and `.../budget/clear`).
        case unitBudgetChanges
        /// The node serves how the org is doing, with the funding of every node (`GET /api/orgs/<org>/progress`).
        case orgProgress
        /// The node keeps a read mark for each conversation and counts the new replies (`unread`; `POST .../conversations/<target>/read`).
        case conversationUnread
        /// The node searches the names, the teams and the kept messages of the conversations (`POST /api/conversations/search`).
        case conversationSearch
        /// The node serves how far each project moved in the last 24 hours, in five windows (`GET /api/orgs/<org>/progress/projects`), for the owner.
        case projectProgress
        /// The node serves its plugins, the panels of a unit's plugins and the attachments of an org, and takes `PUT` and `DELETE` on a unit's plugin (`GET /api/plugins`, `/api/orgs/<org>/plugins`, `/api/orgs/<org>/units/<unit>/plugins`). The owner's alone.
        case plugins
        /// The node says which version of an org's definition each node holds and how far each team is, for the owner (`GET /api/orgs/<org>/convergence`, `docs/protocol.md`, "Convergence").
        case convergence
        /// The node takes a device change `"op": "rename"`, which gives one of the person's devices a new label (`docs/protocol.md`, "Devices").
        case deviceRename
        /// The node takes the owner's change of who may write to a team's agents (`POST /api/orgs/<org>/teams/<team>/talk-custody`).
        case talkCustodyChanges
        /// The node signs a held change on the approval of an owner's device (`docs/protocol.md`, "An approval of a held change"), whether or not the owner turned approvals on.
        case heldApprovals
        /// The node gives a team's members what each of its agents plans and does (`GET /api/orgs/<org>/teams/<team>/timelines`, `docs/protocol.md`, "Timelines").
        case timelines
    }
}

/// A value that is `nil` when it is not the form asked for, so that one entry of a dictionary does not take the others with it.
private struct Lenient<Value: Decodable & Sendable>: Decodable, Sendable {
    let value: Value?

    init(from decoder: any Decoder) throws {
        value = try? decoder.singleValueContainer().decode(Value.self)
    }
}

/// The Client API versions a node serves: its own (`current`) and the oldest it still answers as (`oldest`).
public struct ClientApiRange: Decodable, Equatable, Sendable {
    public let current: Int
    public let oldest: Int

    public init(current: Int, oldest: Int) {
        self.current = current
        self.oldest = oldest
    }
}

/// The Client API version this app speaks: the one its calls and its reading of the answers are made for. It goes up with a change of the
/// Client API that the app has been made to follow (`docs/compatibility.md`, "Node and apps").
public enum ClientApi {
    public static let spoken = 1
}
