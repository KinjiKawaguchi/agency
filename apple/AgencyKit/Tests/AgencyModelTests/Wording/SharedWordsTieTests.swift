@testable import AgencyModel
import Foundation
import Testing

/// The app's fixed words that the web says too are the web's, letter for letter: each is looked for among the words of the web's Japanese file that says it, so that a change
/// of the word on either side fails here (and the side that is wrong is changed to the owner's design). The list is the app's fixed words (a word without a hole) that were the
/// same as a word of the web's when it was made; a word with holes, and a word the web does not say, are tied by `InboxWordsTieTests`, `SettingsWordsTieTests` and
/// `NoticeWordsTieTests` or are the app's own.
@Suite("The app's fixed words are the web's")
struct SharedWordsTieTests {
    /// The web file (`web/src/i18n/ja/<name>.ts`) that says the word, and the app's word.
    private static let words: [(file: String, word: String)] = [
        ("shell", Ja.Desk.title),
        ("shell", Ja.Desk.loading),
        ("shell", Ja.Desk.reload),
        ("devices", Ja.Desk.homeNode),
        ("devicesPage", Ja.Devices.title),
        ("devicesPage", Ja.Devices.intro),
        ("metrics", Ja.Devices.pushTitle),
        ("devicesPage", Ja.Devices.compare),
        ("devicesPage", Ja.Devices.confirm),
        ("deviceRemoval", Ja.Devices.Remove.cancel),
        ("deviceRemoval", Ja.Devices.Remove.removing),
        ("costs", Ja.Funding.unknownUsage),
        ("devices", Ja.HomeNodes.title),
        ("settingsNode", Ja.HomeNodes.addressField),
        ("desk", Ja.Inbox.title),
        ("inbox", Ja.Inbox.others),
        ("inbox", Ja.Inbox.recent),
        ("inbox", Ja.Inbox.emptyTitle),
        ("inbox", Ja.Inbox.emptyText),
        ("inbox", Ja.Inbox.noMatchTitle),
        ("inbox", Ja.Inbox.noMatchText),
        ("inbox", Ja.Inbox.clearConditions),
        ("desk", Ja.Inbox.searchPlaceholder),
        ("desk", Ja.Inbox.filterButton),
        ("inbox", Ja.Inbox.placesLabel),
        ("inbox", Ja.Inbox.draftersLabel),
        ("inbox", Ja.Inbox.clearAll),
        ("inbox", Ja.Inbox.conditionsLabel),
        ("inbox", Ja.Inbox.noMatches),
        ("desk", Ja.Inbox.loading),
        ("inbox", Ja.Inbox.readAgain),
        ("desk", Ja.Inbox.signAt),
        ("inbox", Ja.Inbox.signRun),
        ("inbox", Ja.Inbox.copy),
        ("inbox", Ja.Inbox.copied),
        ("desk", Ja.Inbox.othersWaitingUnnamed),
        ("inbox", Ja.InboxItem.nothingOpen),
        ("desk", Ja.InboxItem.recommended),
        ("requestText", Ja.InboxItem.replyLabel),
        ("desk", Ja.InboxItem.reply),
        ("desk", Ja.InboxItem.comment),
        ("nativeInbox", Ja.InboxItem.needOption),
        ("desk", Ja.InboxItem.barLabel),
        ("desk", Ja.InboxItem.decideOrComment),
        ("desk", Ja.InboxItem.barComment),
        ("requestText", Ja.InboxItem.explanationBackground),
        ("requestText", Ja.InboxItem.explanationIfNobodyDecides),
        ("requestText", Ja.InboxItem.explanationRecommended),
        ("requestText", Ja.InboxItem.explanationEffectBetter),
        ("requestText", Ja.InboxItem.explanationEffectWorse),
        ("requestText", Ja.InboxItem.explanationDone),
        ("requestText", Ja.InboxItem.explanationTodo),
        ("requestText", Ja.InboxItem.explanationChanged),
        ("requestText", Ja.InboxItem.explanationChangedRead),
        ("desk", Ja.InboxItem.confirmLabel),
        ("desk", Ja.InboxItem.confirmTitle),
        ("nativeInbox", Ja.InboxItem.commentOnly),
        ("desk", Ja.InboxItem.confirmSkip),
        ("desk", Ja.InboxItem.confirmSend),
        ("nativeInbox", Ja.InboxItem.confirmRow),
        ("nativeInbox", Ja.InboxItem.confirmShown),
        ("nativeInbox", Ja.InboxItem.confirmHidden),
        ("inbox", Ja.InboxItem.decidedFailed),
        ("nativeInbox", Ja.InboxItem.threadLabel),
        ("nativeInbox", Ja.InboxItem.jumpToFirst),
        ("desk", Ja.InboxItem.foldOlder),
        ("claim", Ja.Key.Unusable.tryAgain),
        ("claim", Ja.Loading.tryAgain),
        ("shell", Ja.Loading.loading),
        ("metrics", Ja.NodeSpeed.title),
        ("metrics", Ja.NodeSpeed.unavailable),
        ("metrics", Ja.NodeSpeed.couldNotAnswer),
        ("metrics", Ja.NodeSpeed.none),
        ("metrics", Ja.NodeSpeed.Budget.title),
        ("metrics", Ja.NodeSpeed.Budget.noReads),
        ("metrics", Ja.NodeSpeed.Budget.overRoutes),
        ("metrics", Ja.NodeSpeed.Groups.title),
        ("metrics", Ja.NodeSpeed.Groups.callsTitle),
        ("metrics", Ja.NodeSpeed.Groups.group),
        ("metrics", Ja.NodeSpeed.Groups.requests),
        ("metrics", Ja.NodeSpeed.Groups.inNodeRead),
        ("metrics", Ja.NodeSpeed.Trend.title),
        ("metrics", Ja.NodeSpeed.Trend.lead),
        ("metrics", Ja.NodeSpeed.Trend.approximateNote),
        ("metrics", Ja.NodeSpeed.Trend.budgetNote),
        ("metrics", Ja.NodeSpeed.Trend.onlyShort),
        ("metrics", Ja.NodeSpeed.Trend.inNodeReads),
        ("metrics", Ja.NodeSpeed.Trend.show),
        ("metrics", Ja.NodeSpeed.Trend.calls),
        ("metrics", Ja.NodeSpeed.Objectives.lead),
        ("metrics", Ja.NodeSpeed.Objectives.undetermined),
        ("metrics", Ja.NodeSpeed.Objectives.unknown),
        ("desk", Ja.Outbox.sendAgain),
        ("outcomes", Ja.Outcomes.note),
        ("outcomes", Ja.Outcomes.rose),
        ("outcomes", Ja.Outcomes.fell),
        ("outcomes", Ja.Outcomes.unchanged),
        ("outcomes", Ja.Outcomes.correlation),
        ("outcomes", Ja.Outcomes.notShipped),
        ("outcomes", Ja.Outcomes.shipDateUnknown),
        ("devicesPage", Ja.Pairing.compare),
        ("desk", Ja.Recovery.ownerCanCancel),
        ("desk", Ja.Recovery.notYours),
        ("desk", Ja.Recovery.replacesRecoveryKey),
        ("rootChanges", Ja.RootChanges.signTogetherBefore),
        ("rootChanges", Ja.RootChanges.signTogetherAfter),
        ("settingsScreen", Ja.Settings.security),
        ("settingsScreen", Ja.Settings.connections),
        ("settingsScreen", Ja.Settings.notMeasured),
        ("settingsScreen", Ja.Settings.unreadable),
        ("nativeInbox", Ja.Settings.confirmSwitch),
        ("nativeInbox", Ja.Settings.confirmShown),
        ("nativeInbox", Ja.Settings.confirmHidden),
        ("nativeInbox", Ja.Settings.confirmHint),
        ("shell", Ja.Tabs.desk),
        ("shell", Ja.Tabs.talk),
        ("shell", Ja.Tabs.organization),
        ("shell", Ja.Tabs.settings),
        ("talk", Ja.Talk.title),
        ("talk", Ja.Talk.talkTo),
        ("talk", Ja.Talk.unavailable),
        ("talk", Ja.Talk.empty),
        ("talk", Ja.Talk.teamsMissing),
        ("talkNative", Ja.Talk.awaitingReply),
        ("talkNative", Ja.Talk.noConversation),
        ("talk", Ja.Talk.reading),
        ("talkNative", Ja.Talk.nothingWritten),
        ("talk", Ja.Talk.away),
        ("talkNative", Ja.Talk.held),
        ("talk", Ja.Talk.noReplyYet),
        ("talkNative", Ja.Talk.readFailed),
        ("talk", Ja.Talk.Message.unknown),
        ("desk", Ja.Talk.Kept.sending),
        ("desk", Ja.Talk.Kept.heading),
        ("talk", Ja.Talk.Composer.hidden),
    ]

    /// Every string of one of the web's word files, as written (an escaped quote is the quote).
    private static func literals(in name: String, from file: String = #filePath) throws -> Set<String> {
        var url = URL(fileURLWithPath: file)
        for _ in 0..<6 { url.deleteLastPathComponent() }
        let source = Array(try String(contentsOf: url.appendingPathComponent("web/src/i18n/ja/\(name).ts"), encoding: .utf8).unicodeScalars)
        var found = Set<String>()
        var index = 0
        while index < source.count {
            let quote = source[index]
            guard quote == "'" || quote == "`" || quote == "\"" else { index += 1; continue }
            index += 1
            var text = String.UnicodeScalarView()
            while index < source.count, source[index] != quote {
                if source[index] == "\\", index + 1 < source.count { index += 1 }
                text.append(source[index])
                index += 1
            }
            index += 1
            found.insert(String(text))
        }
        return found
    }

    @Test("each fixed word is a word of the web's file that says it")
    func same() throws {
        var cache: [String: Set<String>] = [:]
        for (file, word) in Self.words {
            let known = try cache[file] ?? Self.literals(in: file)
            cache[file] = known
            #expect(known.contains(word), "the web's \(file).ts does not say \"\(word)\"")
        }
        #expect(Self.words.count > 100, "the list is read")
    }

    @Test("the reading of a web file sees a string, an escaped quote and a template")
    func readerSees() throws {
        let known = try Self.literals(in: "settingsScreen")
        #expect(known.contains("セキュリティ") && known.contains("ホームノード"))
        #expect(!known.contains("セキュリティ。"))
    }
}
