import Foundation
import Testing

/// A label the node gives is shown without the characters that can reorder it (`NodeLabel`, applied when it is decoded). This reads the
/// wire types and fails for a field that is named like a label and is not decoded that way, so that a new one is not forgotten: any
/// `label`, `name`, `member`, `device`, `what`, `from`, `to`, `choiceLabel`, `reason`, `title`, `text`, `context`, `document`, `detail`, `status`, `note`, `summary` or `message` that is a `String` must be `@Shown`, `@ShownIfPresent`, `@ShownText` or `@ShownTextIfPresent`,
/// or be named here with why it is not one.
@Suite("Labels on the wire are all shown without hidden characters")
struct ShownLabelsGuardTests {
    /// What is allowed not to be `@Shown`, and why. Anything new fails until it is read and named here.
    private static let allowed: [String: String] = [
        "AgencyKit/Sources/AgencyAPI/Wire/OrgConvergence.swift:ConvergenceNode.public let label: String":
            "another node's label as the home node records it: its reader shows it with `NodeLabel.shown` (`ConvergenceText.printable`)",
        "AgencyKit/Sources/AgencyAPI/Wire/Diagnostics.swift:DiagnosticPayload.public let from: String":
            "what the app sends, built from the system's report of its own failure: the span's time as RFC 3339, never read from a node, never drawn",
        "AgencyKit/Sources/AgencyAPI/Wire/Diagnostics.swift:DiagnosticPayload.public let to: String":
            "what the app sends, built from the system's report of its own failure: the span's time as RFC 3339, never read from a node, never drawn",
        "AgencyKit/Sources/AgencyAPI/Wire/Metrics.swift:LatencySeries.public let name: String":
            "a route template or a call (`runtime view`) that the node writes itself, never something a person named",
        "AgencyKit/Sources/AgencyAPI/Wire/Evaluation.swift:ParticipantEvaluation.public let name: String":
            "a participant's name: its reader shows it with `NodeLabel.shown` as it decodes it (`ParticipantEvaluation.init(from:)`)",
        "AgencyKit/Sources/AgencyAPI/Wire/Plugins.swift:SettingSpec.public let name: String":
            "a setting's id, which the attachment names it by: matched and never drawn (the label beside it is shown)",
        "AgencyKit/Sources/AgencyAPI/Wire/RootChanges.swift:RootChangeRef.public let what: String?":
            "the node's words for a held change: its reader shows it with `NodeLabel.shown` (`RootChangeRef.init(from:)`)",
        "AgencyKit/Sources/AgencyAPI/Wire/RootChanges.swift:RootChangeRef.public let member: String?":
            "what a held change names: its reader shows it with `NodeLabel.shown` (`RootChangeRef.init(from:)`)",
        "AgencyKit/Sources/AgencyAPI/Wire/RootChanges.swift:RootChangeRef.public let label: String?":
            "what a held change names: its reader shows it with `NodeLabel.shown` (`RootChangeRef.init(from:)`)",
        "AgencyKit/Sources/AgencyAPI/Wire/RootChanges.swift:RootChangeRef.public let device: String?":
            "what a held change names: its reader shows it with `NodeLabel.shown` (`RootChangeRef.init(from:)`)",
        "AgencyKit/Sources/AgencyAPI/Wire/RootChanges.swift:HeldNewKpi.public let label: String":
            "the name of the KPI a held change adds: its reader shows it with `NodeLabel.shown` (`HeldNewKpi.init(from:)`)",
        "AgencyKit/Sources/AgencyAPI/Wire/TeamSnapshot.swift:TeamSnapshot.public let name: String":
            "a participant's name in the team's runtime (`TeamSnapshot.Party.name`): it is only matched with `PersonStatus.id` to find which participant is an org agent or person, and never drawn",
        "AgencyKit/Sources/AgencyAPI/Wire/Instant.swift:Instant.public let text: String":
            "a time as the node wrote it: it is read as a time, and an answer with one that cannot be read is refused",
        "AgencyKit/Sources/AgencyAPI/Wire/Metrics.swift:LatencySeries.public let status: String":
            "the class of a status (`2xx`) or the outcome of a call (`ok`, `timeout`) that the node writes itself",
        "AgencyKit/Sources/AgencyAPI/Wire/Outcomes.swift:ObservationInput.public let note: String?":
            "what the owner types and the app sends: not something the node gives",
        "AgencyKit/Sources/AgencyAPI/Wire/RegisteredPushToken.swift:ReportedTime.public let text: String":
            "shown in its initializer (`NodeLabel.shown`), where the time is read from what was written",
        "AgencyKit/Sources/AgencyAPI/Wire/TeamView.swift:Request.public let from: String":
            "the team runtime's name, which finds the person who has it (`Team.person(named:)`), so it is kept as written; a screen draws `shownFrom` (`DeskItem.drafterName`)",
        "AgencyKit/Sources/AgencyAPI/Wire/TeamView.swift:Request.public let to: String?":
            "the team runtime's name, kept as written to find the person; a screen draws `shownTo` (`DeskItem.deciderName`)",
        "AgencyKit/Sources/AgencyAPI/Wire/TeamView.swift:ThreadMessage.public let from: String":
            "the team runtime's name of who wrote a message, kept as written; a screen draws `shownFrom`",
        "AgencyKit/Sources/AgencyAPI/Wire/Me.swift:GuestRef.public let member: String?":
            "the id of the hosted member, which the app reads to know the viewer is a guest and never shows",
        "AgencyKit/Sources/AgencyAPI/Wire/Devices.swift:DeviceRequest.public let rawLabel: String":
            "the raw twin of a shown field, for what is signed and sent back: never drawn (see `sentBack`)",
        "AgencyKit/Sources/AgencyAPI/Wire/TeamView.swift:Request.public let rawTitle: String":
            "the raw twin of a shown field, for what is sent back with a decision: never drawn (see `sentBack`)",
        "AgencyKit/Sources/AgencyAPI/Wire/TeamView.swift:RequestOption.public let rawText: String":
            "the raw twin of a shown field, for what is sent back with a decision: never drawn (see `sentBack`)",
        "AgencyKit/Sources/AgencyAPI/Wire/Outcomes.swift:AimReading.public let epicTitle: String?":
            "the epic's title: its reader shows it with `NodeLabel.shown` (`AimReading.init(from:)`)",
        "AgencyKit/Sources/AgencyAPI/Wire/Effort.swift:Effort.public let from: String": "a calendar day, the period's first: never a label",
        "AgencyKit/Sources/AgencyAPI/Wire/Effort.swift:TeamEffort.public let from: String": "a calendar day, the period's first: never a label",
        "AgencyKit/Sources/AgencyAPI/Wire/Evaluation.swift:Evaluation.public let from: String": "a calendar day, the period's first: never a label",
        "AgencyKit/Sources/AgencyAPI/Wire/Evaluation.swift:TeamEvaluation.public let from: String": "a calendar day, the period's first: never a label",
        "AgencyKit/Sources/AgencyAPI/Wire/Outcomes.swift:Outcomes.public let from: String": "a calendar day, the period's first: never a label",
    ]

    /// What the app sends back to the node or signs is the value the node gave, never the shown one: a display transform must not change
    /// what is signed, or the signature covers bytes nobody sent. A field that is shown at decode and sent back has a twin that is the raw
    /// value (`$field` of the wrapper), and the sending reads the twin. Anything new that is sent back is named here with where.
    /// Strings inside the cases of an enum the node's words are read into (`case refused(message: String)`) are text too, and are shown where
    /// the enum is decoded or made: named here with where, since a `let` or `var` is all the scan above sees.
    private static let allowedPayloads: [String: String] = [
        "AgencyKit/Sources/AgencyAPI/Wire/OrgConvergence.swift:ConvergenceNode.case unreachable.reason":
            "the sentence another node wrote for why it could not be read: its reader makes it one printable line of at most 200 characters (`ConvergenceText.line`), and the screen draws it only for a reason code it does not know",
        "AgencyKit/Sources/AgencyAPI/Wire/FundingOverview.swift:NodeFunding.case unreachable.reason":
            "the home node's own fixed words for why a node could not be read, shown where `NodeFunding` is decoded (`NodeLabel.shown`); a screen says only that it could not be read",
        "AgencyKit/Sources/AgencyAPI/Wire/Explanation.swift:Explanation.case mock.title":
            "the mock's title, shown where the part is decoded (`Shown`); its page is the author's as written and is drawn only in the sandbox of \"Mocks\", and its fallback is shown as text (`ShownText`)",
        "AgencyKit/Sources/AgencyAPI/Wire/Outcomes.swift:KpiObservation.case connector.name":
            "the connector's name, shown where the source is decoded (`NodeLabel.shown`)",
        "AgencyKit/Sources/AgencyAPI/Wire/Decisions.swift:DecisionState.case queued.lastError":
            "shown where `DecisionState` is decoded (`NodeLabel.shownText`)",
        "AgencyKit/Sources/AgencyAPI/Wire/Decisions.swift:DecisionState.case refused.message":
            "shown where `DecisionState` is decoded (`NodeLabel.shownText`)",
        "AgencyKit/Sources/AgencyAPI/Wire/TeamSnapshot.swift:TeamSnapshot.case replica.error":
            "shown where the source is decoded (`NodeLabel.shownText`)",
        "AgencyKit/Sources/AgencyAPI/Wire/Conversations.swift:ConversationItem.case message.text":
            "shown where the entry is decoded (`@ShownText` of `ConversationItem.Candidate`)",
        "AgencyKit/Sources/AgencyAPI/Wire/Conversations.swift:ConversationItem.case message.reason":
            "shown where the entry is decoded (`@ShownIfPresent` of `ConversationItem.Candidate`)",
        "AgencyKit/Sources/AgencyAPI/Wire/Explanation.swift:Explanation.case bars.title":
            "shown where the part is decoded (`PartSlot`: `Shown` for a title or a cell, `ShownText` for a text, a caution and a source)",
        "AgencyKit/Sources/AgencyAPI/Wire/Explanation.swift:Explanation.case caution.text":
            "shown where the part is decoded (`PartSlot`: `Shown` for a title or a cell, `ShownText` for a text, a caution and a source)",
        "AgencyKit/Sources/AgencyAPI/Wire/Explanation.swift:Explanation.case checklist.title":
            "shown where the part is decoded (`PartSlot`: `Shown` for a title or a cell, `ShownText` for a text, a caution and a source)",
        "AgencyKit/Sources/AgencyAPI/Wire/Explanation.swift:Explanation.case delta.title":
            "shown where the part is decoded (`PartSlot`: `Shown` for a title or a cell, `ShownText` for a text, a caution and a source)",
        "AgencyKit/Sources/AgencyAPI/Wire/Explanation.swift:Explanation.case source.text":
            "shown where the part is decoded (`PartSlot`: `Shown` for a title or a cell, `ShownText` for a text, a caution and a source)",
        "AgencyKit/Sources/AgencyAPI/Wire/Explanation.swift:Explanation.case table.title":
            "shown where the part is decoded (`PartSlot`: `Shown` for a title or a cell, `ShownText` for a text, a caution and a source)",
        "AgencyKit/Sources/AgencyAPI/Wire/Explanation.swift:Explanation.case text.text":
            "shown where the part is decoded (`PartSlot`: `Shown` for a title or a cell, `ShownText` for a text, a caution and a source)",
        "AgencyKit/Sources/AgencyAPI/Wire/Explanation.swift:Explanation.case text.title":
            "shown where the part is decoded (`PartSlot`: `Shown` for a title or a cell, `ShownText` for a text, a caution and a source)",
        "AgencyKit/Sources/AgencyAPI/Wire/Activity.swift:ActivityEvent.case itemAdded.title":
            "shown where the event is decoded (`@Shown` of the private payload of `ActivityEvent.Candidate`)",
        "AgencyKit/Sources/AgencyAPI/Wire/Activity.swift:ActivityEvent.case message.from":
            "shown where the event is decoded (`@Shown` of the private payload of `ActivityEvent.Candidate`)",
        "AgencyKit/Sources/AgencyAPI/Wire/Activity.swift:ActivityEvent.case message.summary":
            "shown where the event is decoded (`@Shown` of the private payload of `ActivityEvent.Candidate`)",
        "AgencyKit/Sources/AgencyAPI/Wire/Activity.swift:ActivityEvent.case message.to":
            "shown where the event is decoded (`@Shown` of the private payload of `ActivityEvent.Candidate`)",
        "AgencyKit/Sources/AgencyAPI/Wire/Activity.swift:ActivityEvent.case prMerged.title":
            "shown where the event is decoded (`@Shown` of the private payload of `ActivityEvent.Candidate`)",
        "AgencyKit/Sources/AgencyAPI/Wire/Activity.swift:ActivityEvent.case prOpened.title":
            "shown where the event is decoded (`@Shown` of the private payload of `ActivityEvent.Candidate`)",
        "AgencyKit/Sources/AgencyAPI/Wire/Activity.swift:ActivityEvent.case statusChanged.title":
            "shown where the event is decoded (`@Shown` of the private payload of `ActivityEvent.Candidate`)",
        "AgencyKit/Sources/AgencyAPI/NodeError.swift:NodeError.case http.message":
            "shown where the error is made from a refusal (`NodeClient.refusalText`); the other places that make one pass the app's own words",
        "AgencyKit/Sources/AgencyAPI/NodeError.swift:NodeError.case busy.message":
            "shown where the error is made from a refusal (`NodeClient.refusalText`), the same text `http` carries",
    ]

    private static let sentBack: [String: (twin: String, why: String)] = [
        "AgencyKit/Sources/AgencyAPI/Wire/Devices.swift:DeviceRequest.label":
            ("rawLabel", "the label of the device that asks to be added is signed in the change that adds it (`DeviceChangeSender`)"),
        "AgencyKit/Sources/AgencyAPI/Wire/TeamView.swift:Request.title":
            ("rawTitle", "the request's title is sent with a decision for the node's decision log (`PreparedDecision.title`)"),
        "AgencyKit/Sources/AgencyAPI/Wire/TeamView.swift:RequestOption.text":
            ("rawText", "the chosen option's text is sent with a decision for the decision log (`PreparedDecision.choiceLabel`)"),
    ]

    @Test("a field that is sent back to the node has a twin that is what the node wrote, and the sending reads it")
    func sentBackIsRaw() throws {
        var url = URL(fileURLWithPath: #filePath)
        for _ in 0..<4 { url.deleteLastPathComponent() }
        for (field, entry) in Self.sentBack {
            let parts = field.split(separator: ":", maxSplits: 1).map(String.init)
            let source = try String(contentsOf: url.appendingPathComponent(parts[0]), encoding: .utf8)
            let name = String(parts[1].split(separator: ".").last ?? "")
            #expect(source.contains("public var \(entry.twin): String { $\(name) }"), Comment(rawValue: "\(field): \(entry.why)"))
        }
        let sender = try String(contentsOf: url.appendingPathComponent("AgencyKit/Sources/AgencyModel/Devices/DeviceChangeSender.swift"), encoding: .utf8)
        let reply = try String(contentsOf: url.appendingPathComponent("AgencyKit/Sources/AgencyModel/Desk/DeskReply.swift"), encoding: .utf8)
        #expect(sender.contains("label: request.rawLabel") && !sender.contains("label: request.label"))
        #expect(reply.contains("item.request.rawTitle") && reply.contains("$0.rawText") && !reply.contains("item.request.title"))
    }

    /// A field with one of these names is an id, a key, a time or a code the node writes for the app, in every wire type that has one: it is matched, sent back or read, and never drawn
    /// as it is. A new field of one of these names is trusted to be that; a new name is not.
    private static let namedStrings: [String: String] = [
        "AgencyKit/Sources/AgencyAPI/Wire/ExplanationPage.swift:.public let html: String":
            "a request's page as the author wrote it: held only when the node would take it (a hidden character other than a newline, a tab and a carriage return refuses it), never drawn as text, and drawn only in the frame of its own",
        "AgencyKit/Sources/AgencyAPI/Wire/OrgConvergence.swift:ConvergenceNode.public let origin: String":
            "another node's address as the home node records it: its reader shows it with `NodeLabel.shown` (`ConvergenceText.printable`) and it names the row, never opened",
        "AgencyKit/Sources/AgencyAPI/Wire/SeatClaims.swift:ClaimLink.public let link: String":
            "a claim link, copied as it is: one with a hidden character is refused where it is decoded (`ClaimLink.init(from:)`), never cleaned into another address",
        "AgencyKit/Sources/AgencyAPI/Wire/RootChanges.swift:HeldNewKpi.public let currency: String?":
            "a currency's code, drawn where it is not US dollars: its reader shows it with `NodeLabel.shown` (`HeldNewKpi.init(from:)`)",
        "AgencyKit/Sources/AgencyAPI/Wire/RootChanges.swift:HeldNewKpi.public let goodWhen: String?":
            "which way is better, a word of the node's that the app tests for and never draws",
        "AgencyKit/Sources/AgencyAPI/Wire/RootChanges.swift:RootChangeRef.public let epic: String?":
            "the project an aim is of, somebody's text: its reader shows it with `NodeLabel.shown` (`RootChangeRef.init(from:)`)",
        "AgencyKit/Sources/AgencyAPI/Wire/RootChanges.swift:RootChangeRef.public let replaces: String?":
            "what a held change names: its reader shows it with `NodeLabel.shown` (`RootChangeRef.init(from:)`)",
        "AgencyKit/Sources/AgencyAPI/Wire/RootChanges.swift:RootChangeRef.public let value: String?":
            "the value a target is given, as the node wrote it: its reader shows it with `NodeLabel.shown` (`RootChangeRef.init(from:)`)",
        "AgencyKit/Sources/AgencyAPI/Wire/RootChanges.swift:RootChangeRef.public let custody: [String]?":
            "the custodies a held change lets write, each shown: its reader shows it with `NodeLabel.shown` (`RootChangeRef.init(from:)`)",
        "AgencyKit/Sources/AgencyAPI/Wire/RootChanges.swift:RootChangeRef.public let changes: [String]?":
            "the lines of an agent's held change, each shown: its reader shows it with `NodeLabel.shown` (`RootChangeRef.init(from:)`)",
        "AgencyKit/Sources/AgencyAPI/Wire/HeldApprovalTerms.swift:HeldApprovalTerms.public let root: String":
            "the org's root key, which the app signs back as it came (`HeldApproval.validate` refuses what is no key): never drawn",
        "AgencyKit/Sources/AgencyAPI/Wire/HeldApprovalTerms.swift:HeldApprovalTerms.public let afterDigest: String":
            "the digest of the newest version, which the app signs back as it came (`HeldApproval.validate` refuses what is no digest): never drawn",
        "AgencyKit/Sources/AgencyAPI/Wire/Plugins.swift:SettingSpec.public let choices: [String]":
            "the words a choice is one of, each shown as it decodes (`SettingSpec.init(from:)` reads them as `Shown`); the node refuses a hidden character in one, so what is sent back is what was read",
        "AgencyKit/Sources/AgencyAPI/Wire/Plugins.swift:Beyond.public let items: [String]":
            "the names of what breaks a rule, each shown as it decodes (`Beyond.init(from:)` reads them as `Shown`)",
        "AgencyKit/Sources/AgencyAPI/Wire/Plugins.swift:RuleLimit.public let rule: String":
            "a rule's id, which the app sends back with the limit the owner typed",
        "AgencyKit/Sources/AgencyAPI/Wire/Plugins.swift:RuleLimit.public let limit: String":
            "the limit the owner typed, as decimal text, which the app sends and the node answers back; a screen draws the limit of `PanelRule`, which is shown",
        "AgencyKit/Sources/AgencyAPI/Wire/Plugins.swift:PluginAttachment.public let onBroken: [String]":
            "what a broken rule does, a word of the node's (`mark`) that the app tests for and never draws",
        "AgencyKit/Sources/AgencyAPI/Wire/Plugins.swift:Panel.public let onBroken: [String]?":
            "what a broken rule does, a word of the node's (`mark`) that the app tests for, sends back as it came and never draws",
        "AgencyKit/Sources/AgencyAPI/Wire/Plugins.swift:PluginAttachInput.public let onBroken: [String]?":
            "what a broken rule does, a word the app sends (`mark`), never drawn",
        "AgencyKit/Sources/AgencyAPI/Wire/Diagnostics.swift:AppBuild.public let build: String":
            "what the app sends and keeps in its own pending file, built from the system's report of its own failure (the app's version and build, the OS, a binary's file name and UUID, the OS's reason): never read from a node, never drawn",
        "AgencyKit/Sources/AgencyAPI/Wire/Diagnostics.swift:AppBuild.public let version: String":
            "what the app sends and keeps in its own pending file, built from the system's report of its own failure (the app's version and build, the OS, a binary's file name and UUID, the OS's reason): never read from a node, never drawn",
        "AgencyKit/Sources/AgencyAPI/Wire/Diagnostics.swift:DiagnosticFrame.public let binary: String":
            "what the app sends and keeps in its own pending file, built from the system's report of its own failure (the app's version and build, the OS, a binary's file name and UUID, the OS's reason): never read from a node, never drawn",
        "AgencyKit/Sources/AgencyAPI/Wire/Diagnostics.swift:DiagnosticFrame.public let uuid: String":
            "what the app sends and keeps in its own pending file, built from the system's report of its own failure (the app's version and build, the OS, a binary's file name and UUID, the OS's reason): never read from a node, never drawn",
        "AgencyKit/Sources/AgencyAPI/Wire/Diagnostics.swift:DiagnosticPayload.public let terminationReason: String?":
            "what the app sends and keeps in its own pending file, built from the system's report of its own failure (the app's version and build, the OS, a binary's file name and UUID, the OS's reason): never read from a node, never drawn",
        "AgencyKit/Sources/AgencyAPI/Wire/Diagnostics.swift:DiagnosticReport.public let os: String":
            "what the app sends and keeps in its own pending file, built from the system's report of its own failure (the app's version and build, the OS, a binary's file name and UUID, the OS's reason): never read from a node, never drawn",
        "AgencyKit/Sources/AgencyAPI/Wire/FundingOverview.swift:NodeFunding.public let origin: String":
            "the origin of a node, which is its identity: matched with the origins of the teams' nodes, never drawn (its label is)",
        "AgencyKit/Sources/AgencyAPI/Wire/FundingOverview.swift:FundingSource.public let origin: String":
            "the origin of the node a same subscription is on: matched with the nodes' origins, and drawn only through `NodeLabel.shown` when no node of the answer has it (`UnitSubscriptions.same`)",
        "AgencyKit/Sources/AgencyAPI/Wire/FundingOverview.swift:FundingSource.public let source: String":
            "the id of the source a same subscription is: matched with the sources of that node, and drawn only through `NodeLabel.shown` when none has it (`UnitSubscriptions.same`)",
        "AgencyKit/Sources/AgencyAPI/Wire/FundingOverview.swift:SourceThreshold.public let source: String":
            "the id of a source of the home node, matched with the source's id, never drawn",
        "AgencyKit/Sources/AgencyAPI/Wire/Decisions.swift:DecisionEntry.public let choice: String?":
            "the key of the option the owner chose, which the app sent: never drawn",
        "AgencyKit/Sources/AgencyAPI/Wire/OrgHistoryAnswer.swift:HistoryEntry.public let at: String?":
            "when the root signed a version, as the node wrote it: read as a time (`Timestamp.date(from:)`) and drawn only as the time it reads as",
        "AgencyKit/Sources/AgencyAPI/Wire/Outcomes.swift:KpiSeries.public let uncounted: String?":
            "why a plugin has no number, a word of the node's that the app tests for and never draws (`KpiCard.SourceGap`)",
        "AgencyKit/Sources/AgencyAPI/Wire/Outcomes.swift:AimReading.public let epic: String":
            "the epic's item reference as the aim names it: its reader shows it with `NodeLabel.shown` (`AimReading.init(from:)`)",
        "AgencyKit/Sources/AgencyAPI/Wire/OrgDefinition.swift:TeamAim.public let epic: String":
            "the epic's item reference as the team's plan names it: compared whole with the tickets' (`rawRef`) to find a project's aims, and never drawn",
        "AgencyKit/Sources/AgencyAPI/Wire/Outcomes.swift:AimReading.public let overlapping: [String]":
            "the references of the other epics: its reader shows each with `NodeLabel.shown` (`AimReading.init(from:)`)",
    ]

    /// The ids of a timeline's steps: `step` alone is too wide a name to trust on every type.
    private static let stepIds: [String: String] = [
        "AgencyKit/Sources/AgencyAPI/Wire/Timelines.swift:BackgroundRun.public let step: String?": "the id of the step a run was started under, matched within the plan and never drawn",
        "AgencyKit/Sources/AgencyAPI/Wire/Timelines.swift:StepRequest.public let step: String": "the id of the step a request was raised at, matched within the plan and never drawn",
    ]

    private static let identifiers: [String: String] = [
        "id": "an id", "org": "an org id", "team": "a team id", "unit": "a unit id", "parent": "a unit or department id", "head": "a member id",
        "heads": "member ids", "party": "a participant name that is matched, never drawn", "node": "a node id", "nodeId": "a node id", "department": "a department id",
        "account": "an account id", "reportsTo": "a member id", "orgAgent": "an org agent's id", "talkWith": "a target the app sends a message to, offered only when it fits the rule",
        "target": "the target of an envelope the app sends", "prioritizeWith": "the target of a priority decision the app sends", "createWith": "the target of a new-task decision the app sends", "project": "an epic's reference, matched with the tickets' and never drawn (the tickets name it)", "cut": "team ids, matched with the unit's teams and never drawn",
        "plugin": "a plugin id", "rule": "a rule id", "readAt": "a time as the node wrote it, read as a time (`Panel.readTime`)", "key": "the key of an option", "by": "the id of the member who decided, compared with the account id", "blocks": "participant names that are matched, never drawn",
        "issue": "an issue reference, never drawn", "kpi": "a KPI id; a screen that has no label for it draws `NodeLabel.shown` of it", "person": "a participant name that is matched; a screen draws its label, else `NodeLabel.shown` of it",
        "enteredBy": "a member id, never drawn", "group": "a name of the node's own route groups", "peer": "a node the node names itself", "client": "a client the node names itself",
        "kind": "a word the node writes itself", "capabilities": "the words the app tests for", "oldestApp": "versions", "events": "event names the app registers",
        "date": "a calendar day", "until": "a calendar day", "weekStart": "a calendar day", "since": "a calendar day", "shippedOn": "a calendar day", "readableFrom": "a calendar day",
        "generatedAt": "a time as the node wrote it, shown as a time", "receivedAt": "a time", "takesEffectAt": "a time",
        "publicKey": "a key", "newRootKey": "a key", "fingerprint": "a fingerprint", "signature": "a signature", "signer": "a signer's key", "token": "a push token", "writeToken": "a token the app sends",
        "deviceId": "an id", "seat": "the member id of a seat, sent back and never drawn (the label beside it is shown)", "pairingCode": "a code the app reads out", "url": "an address the app opens or checks (`HomeNodeURL`)", "dataDir": "a path the node writes; shown only through a check of its characters",
        "command": "shown only after `PairingStore.command(in:)` refuses a control character",
        "inReplyTo": "the ids of the owner's messages a reply answers, matched and never drawn", "viewer": "a participant name that is matched, never drawn", "reader": "an account id that is matched, never drawn", "mine": "ids of requests", "waitingOnViewer": "participant names that are matched", "ruleRequests": "ids of the requests the node filed for a broken rule, matched against the requests and never drawn",
    ]

    @Test("every text or list of texts on the wire is shown, or is an identifier, or is named with why not")
    func everyStringIsShownOrAnIdentifier() throws {
        let found = try Self.strings()
        let unnamed = found.filter { !$0.value.shown && Self.identifiers[$0.value.name] == nil && Self.allowed[$0.key] == nil && Self.namedStrings[$0.key] == nil && Self.stepIds[$0.key] == nil }.keys.sorted()
        #expect(unnamed.isEmpty, Comment(rawValue: "a string of the wire that is not shown, not an identifier and not named: \(unnamed)"))
        #expect(found.values.filter(\.shown).count >= 40, "the scan sees the shown fields: \(found.values.filter(\.shown).count)")
    }

    private static let stringField = try! NSRegularExpression(
        pattern: #"^(?:(@\w+)\s+)*public\s+(?:private\(set\)\s+)?(?:let|var)\s+(\w+)\s*:\s*(?:\[String: String\]|\[String\]|String)\??\s*(?:=.*)?$"#
    )

    /// Each `String`, `[String]` or `[String: String]` field of the wire types, by `file:Type.name`, with whether a `@Shown…` wrapper decodes it.
    private static func strings() throws -> [String: (name: String, shown: Bool)] {
        var url = URL(fileURLWithPath: #filePath)
        for _ in 0..<4 { url.deleteLastPathComponent() }
        let wire = url.appendingPathComponent("AgencyKit/Sources/AgencyAPI/Wire")
        var found: [String: (name: String, shown: Bool)] = [:]
        let files = try #require(FileManager.default.enumerator(at: wire, includingPropertiesForKeys: nil))
        for case let file as URL in files where file.pathExtension == "swift" {
            let relative = "AgencyKit/Sources/AgencyAPI/Wire/" + file.lastPathComponent
            var type = ""
            for line in try String(contentsOf: file, encoding: .utf8).split(separator: "\n") {
                let raw = String(line)
                if let match = typeDeclaration.firstMatch(in: raw, range: NSRange(raw.startIndex..., in: raw)), let name = Range(match.range(at: 1), in: raw) { type = String(raw[name]) }
                let text = raw.trimmingCharacters(in: .whitespaces)
                guard let match = stringField.firstMatch(in: text, range: NSRange(text.startIndex..., in: text)), let name = Range(match.range(at: 2), in: text) else { continue }
                let bare = text.split(separator: " ").drop { $0.hasPrefix("@") }.joined(separator: " ").replacingOccurrences(of: "private(set) ", with: "").replacingOccurrences(of: " var ", with: " let ")
                found["\(relative):\(type).\(bare)"] = (String(text[name]), text.hasPrefix("@Shown"))
            }
        }
        return found
    }

    /// The names that read like text a person or an agent wrote, and not like an id or a number.
    private static let nameAlternatives = #"label|name|member|device|what|from|to|reason|title|text|context|document|detail|status|note|summary|message|error|\w+Title|\w+Label|\w+Text|\w+Message|\w+Error"#

    private static let declaration = try! NSRegularExpression(
        pattern: #"public\s+(?:private\(set\)\s+)?(?:let|var)\s+("# + nameAlternatives + #")\s*:\s*String\??(?![\w.])"#
    )

    @Test("every field of the wire types that is named like a label is shown, or is named here with why not")
    func everyLabel() throws {
        let found = try Self.declarations()
        let unshown = found.filter { !$0.value.contains("@Shown") }
        let unnamed = unshown.keys.filter { Self.allowed[$0] == nil }.sorted()
        let stale = Self.allowed.keys.filter { found[$0] == nil || found[$0]?.contains("@Shown") == true }.sorted()
        #expect(unnamed.isEmpty && stale.isEmpty, Comment(rawValue: "not shown and not named: \(unnamed); named but shown or gone: \(stale)"))
        #expect(found.count >= 20, "the scan sees the wire types: \(found.count)")
    }

    @Test("a string inside a case of an enum of the node's words is shown where it is decoded, or is named here with where")
    func everyPayload() throws {
        let found = try Self.payloads()
        let unnamed = found.filter { Self.allowedPayloads[$0] == nil }.sorted()
        let stale = Self.allowedPayloads.keys.filter { !found.contains($0) }.sorted()
        #expect(unnamed.isEmpty && stale.isEmpty, Comment(rawValue: "not named: \(unnamed); named but gone: \(stale)"))
    }

    @Test("the scan of cases sees a string payload named like text, and not one that is not")
    func payloadScanSees() {
        #expect(Self.payloadFields(in: "case refused(message: String)") == ["message"])
        #expect(Self.payloadFields(in: "case queued(attempts: Int, nextAt: Instant, lastError: String?)") == ["lastError"])
        #expect(Self.payloadFields(in: "case http(status: Int, message: String?)") == ["message"])
        #expect(Self.payloadFields(in: "case person(String)").isEmpty && Self.payloadFields(in: "case replica(fetchedAt: Instant?, triedAt: Instant)").isEmpty)
        #expect(Self.payloadFields(in: "case unknown(String)").isEmpty && Self.payloadFields(in: "let message: String").isEmpty)
    }

    @Test("the scan sees a field that is not shown, and one that is")
    func scanSees() {
        func matches(_ line: String) -> Bool { Self.declaration.firstMatch(in: line, range: NSRange(line.startIndex..., in: line)) != nil }
        #expect(matches("    public let label: String"))
        #expect(matches("public struct Z: Decodable { public let label: String }"), "on a line with more")
        #expect(matches("    public let to: String?"))
        #expect(matches("    @Shown public private(set) var label: String"))
        #expect(matches("    @ShownIfPresent public private(set) var choiceLabel: String?"))
        #expect(!matches("    public let id: String"))
        #expect(!matches("    public let from: Instant"))
        #expect(!matches("    public let label: Int"))
    }

    private static let payloadName = #"\b("# + nameAlternatives + #")\s*:\s*String\??"#

    /// The names of the string payloads of a `case` that read like text.
    static func payloadFields(in line: String) -> [String] {
        let trimmed = line.trimmingCharacters(in: .whitespaces)
        guard trimmed.hasPrefix("case "), trimmed.contains("("), let regex = try? NSRegularExpression(pattern: payloadName) else { return [] }
        let whole = NSRange(trimmed.startIndex..., in: trimmed)
        return regex.matches(in: trimmed, range: whole).compactMap { Range($0.range(at: 1), in: trimmed).map { String(trimmed[$0]) } }
    }

    /// `file:Type.case name.field` for each such payload in the wire types and in `NodeError`.
    private static func payloads() throws -> Set<String> {
        var url = URL(fileURLWithPath: #filePath)
        for _ in 0..<4 { url.deleteLastPathComponent() }
        let api = url.appendingPathComponent("AgencyKit/Sources/AgencyAPI")
        var found: Set<String> = []
        let files = try #require(FileManager.default.enumerator(at: api, includingPropertiesForKeys: nil))
        for case let file as URL in files where file.pathExtension == "swift" && (file.path.contains("/Wire/") || file.lastPathComponent == "NodeError.swift") {
            let relative = String(file.path.dropFirst(url.path.count + 1))
            var type = ""
            for line in try String(contentsOf: file, encoding: .utf8).split(separator: "\n") {
                let raw = String(line)
                if let match = typeDeclaration.firstMatch(in: raw, range: NSRange(raw.startIndex..., in: raw)), let name = Range(match.range(at: 1), in: raw) { type = String(raw[name]) }
                let trimmed = raw.trimmingCharacters(in: .whitespaces)
                let caseName = trimmed.dropFirst(5).prefix { $0 != "(" }.trimmingCharacters(in: .whitespaces)
                for field in payloadFields(in: raw) { found.insert("\(relative):\(type).case \(caseName).\(field)") }
            }
        }
        return found
    }

    private static let typeDeclaration = try! NSRegularExpression(pattern: #"^(?:public\s+)?(?:final\s+)?(?:struct|class|enum|actor)\s+(\w+)"#)

    /// `file:Type.declaration` (the declaration without its attributes) to the whole declaration line; the type is the last one declared
    /// above it, so that two fields of one name in a file are two entries.
    private static func declarations() throws -> [String: String] {
        var url = URL(fileURLWithPath: #filePath)
        for _ in 0..<4 { url.deleteLastPathComponent() }
        let wire = url.appendingPathComponent("AgencyKit/Sources/AgencyAPI/Wire")
        var found: [String: String] = [:]
        let files = try #require(FileManager.default.enumerator(at: wire, includingPropertiesForKeys: nil))
        for case let file as URL in files where file.pathExtension == "swift" {
            let relative = "AgencyKit/Sources/AgencyAPI/Wire/" + file.lastPathComponent
            var type = ""
            for line in try String(contentsOf: file, encoding: .utf8).split(separator: "\n") {
                let text = String(line).trimmingCharacters(in: .whitespaces)
                let whole = NSRange(text.startIndex..., in: text)
                // Only a type at the top of the file names the fields below it: a nested one (an enum of words) does not.
                let raw = String(line)
                if let match = typeDeclaration.firstMatch(in: raw, range: NSRange(raw.startIndex..., in: raw)), let name = Range(match.range(at: 1), in: raw) { type = String(raw[name]) }
                guard declaration.firstMatch(in: text, range: whole) != nil else { continue }
                // The declaration itself, without its attributes and with `let` for `var`, as the allowance names it.
                let matched = declaration.firstMatch(in: text, range: whole).flatMap { Range($0.range, in: text) }.map { String(text[$0]) } ?? text
                let bare = matched.replacingOccurrences(of: "private(set) ", with: "").replacingOccurrences(of: " var ", with: " let ")
                found["\(relative):\(type).\(bare)"] = text
            }
        }
        return found
    }
}
