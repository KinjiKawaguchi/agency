import AgencyAPI
import AgencyProtocol
import Foundation
import Observation

/// Where a conversation is read from: the home node's Client API. `NodeClient` is the real one.
public protocol ConversationSource: Sendable {
    func conversation(org: String, team: String, talkWith: String) async throws -> ConversationAnswer
}

extension NodeClient: ConversationSource {}

/// Where the words written for a conversation are kept between launches (a draft per conversation, never for another).
public protocol TalkDraftStorage: Sendable {
    func load(_ key: String) -> String
    func save(_ text: String, for key: String)
}

/// Kept in memory: for tests, and for an app that does not keep drafts.
public final class MemoryTalkDrafts: TalkDraftStorage, @unchecked Sendable {
    private let lock = NSLock()
    private var drafts: [String: String] = [:]

    public init() {}

    public func load(_ key: String) -> String { lock.withLock { drafts[key] ?? "" } }
    public func save(_ text: String, for key: String) { lock.withLock { drafts[key] = text.isEmpty ? nil : text } }
}

/// One line of a conversation as it is drawn: what the node holds, or a message of the owner's that is kept on this device until the node has it.
public struct ThreadEntry: Identifiable, Equatable, Sendable {
    public enum Content: Equatable, Sendable {
        case item(ConversationItem)
        case kept(PendingMessage)
    }

    public let content: Content

    public var id: String {
        switch content {
        case .item(let item): item.id
        case .kept(let pending): pending.id
        }
    }

    /// What copying this entry puts on the pasteboard: the words as they were written, with nothing added. A reply the agent's harness held back has no words.
    public var copyText: String? {
        switch content {
        case .item(.message(_, _, let text, _, _)): text
        case .item(.reply(let reply)): reply.text
        case .item(.held): nil
        case .kept(let pending): pending.text
        }
    }

    /// Whether the owner wrote it: their message as the node holds it, or one kept on this device. A reply, and one held back, is the agent's.
    public var isOwners: Bool {
        switch content {
        case .item(.message): true
        case .kept: true
        case .item(.reply), .item(.held): false
        }
    }

    /// A message of the owner's that did not get through for good: the node refused it or let it expire, or it was refused for good before it was kept as the node's.
    /// Its line is said in the warning colour, apart from the lines that only say where a message waits.
    public var hasProblem: Bool {
        switch content {
        case .item(.message(_, _, _, let state, _)): state == .refused || state == .expired
        case .kept(let pending): pending.isFinallyRefused
        case .item: false
        }
    }
}

/// One conversation with an agent: what was read of it, the owner's words, and what happens when they are sent (#808, part 4). It reads the whole
/// conversation and is read again soon while a reply is awaited (`pollInterval`). The messages kept on this device that the node has not taken yet are shown
/// after what it holds, with where they stand. The device signs each message (Face ID, in the app) before it is kept, and nothing is sent from here: the outbox
/// sends it, again and again, the same signed message.
@MainActor
@Observable
public final class ConversationStore {
    public let org: String
    public let team: String
    public let talkWith: String
    /// The agent's label as the list gave it, until the conversation says it.
    public let agentLabel: String

    /// The conversation: `loading` until the first read has answered, then the conversation. A failed read keeps it (the same conversation with `refreshFailed`), and one that
    /// fails before any has answered is `unreadable`.
    public private(set) var read: Reading<ConversationAnswer, String> = .loading
    public private(set) var needsSignIn = false
    /// What was last read; `nil` when it was never read.
    public var answer: ConversationAnswer? { read.whole }
    /// Read before, and the last read failed: what is shown is the earlier one, said with a note.
    public var isStale: Bool {
        if case .complete(_, let refreshFailed) = read { return refreshFailed != nil }
        return false
    }
    /// Why the conversation could not be read, in words, when there is none to show; `nil` otherwise.
    public var unreadableReason: String? {
        if case .unreadable(let failures) = read { return failures.first?.why }
        return nil
    }
    /// Why the last send was not kept, in words; `nil` when it was kept or none was made.
    public private(set) var sendFailure: String?
    public private(set) var isSigning = false
    /// What the owner has written and not sent. Kept for the conversation, and given back when a kept message is discarded.
    public var draft: String {
        didSet { if !MessageBody.isIdentical(draft, oldValue) { drafts.save(draft, for: draftKey) } }
    }

    /// Called when the words are about to be signed, before they are read: what else writes the draft lets go of what it has not written.
    @ObservationIgnored public var willSign: (@MainActor () -> Void)?

    /// Which device the app is on, for the words that name it.
    public let ownDevice: Ja.Talk.Refusal.Device
    @ObservationIgnored private let source: any ConversationSource
    @ObservationIgnored private let outbox: MessageOutbox
    @ObservationIgnored private let signer: DeviceMessageSigner?
    @ObservationIgnored private let drafts: any TalkDraftStorage
    @ObservationIgnored private let retry: RetryPolicy
    @ObservationIgnored private let now: @Sendable () -> Date

    /// How soon the screen asks again while a reply is awaited, and when it is quiet.
    public static let awaitingInterval: TimeInterval = 3
    public static let quietInterval: TimeInterval = 15
    /// After this long a delivered message with no reply says so, in words and never as a failure.
    public static let noReplyAfter: TimeInterval = 24 * 60 * 60

    /// - Parameter signer: signs a message with this device's key. Without it the conversation only reads.
    public init(
        org: String, team: String, talkWith: String, agentLabel: String, source: any ConversationSource, outbox: MessageOutbox,
        signer: DeviceMessageSigner? = nil, drafts: any TalkDraftStorage = MemoryTalkDrafts(), retry: RetryPolicy = .standard,
        ownDevice: Ja.Talk.Refusal.Device = .iPhone, now: @escaping @Sendable () -> Date = { Date() }
    ) {
        self.ownDevice = ownDevice
        self.org = org
        self.team = team
        self.talkWith = talkWith
        self.agentLabel = agentLabel
        self.source = source
        self.outbox = outbox
        self.signer = signer
        self.drafts = drafts
        self.retry = retry
        self.now = now
        draft = drafts.load("talk:\(org):\(team):\(talkWith)")
    }

    private var draftKey: String { "talk:\(org):\(team):\(talkWith)" }

    /// The agent's label: the conversation's own once it was read.
    public var label: String { answer?.label ?? agentLabel }

    /// The ring of the agent's face: the state the team's runtime gives, and none for a state it does not give, which is never drawn as idle.
    public var presence: Presence? { Presence(agentState: answer?.state) }

    // MARK: Reading

    public func refresh() async {
        do {
            let (source, retry, org, team, talkWith) = (source, retry, org, team, talkWith)
            let conversation = try await retry.run { try await source.conversation(org: org, team: team, talkWith: talkWith) }
            read = .complete(conversation)
            // The messages the node took that this conversation holds now are shown from it, in the place they were shown from before.
            outbox.settle(Set(conversation.entries.map(\.id)))
            needsSignIn = false
        } catch let error as NodeError where error == .sessionExpired || error == .notSignedIn {
            needsSignIn = true
            fail(Ja.Desk.signInEnded)
        } catch is CancellationError {
            // A read that was cancelled says nothing: what was there stays.
        } catch {
            fail(DeskStore.reason(error))
        }
    }

    /// A failed read keeps what was read before, said as stale; with nothing before it, the failure is what there is to show.
    private func fail(_ reason: String) {
        read = answer.map { .complete($0, refreshFailed: reason) } ?? .unreadable(failures: [ReadFailure(why: reason)])
    }

    /// How soon to read again: soon while a reply is awaited (the answer's, or a message kept on this device that has not been taken), and less often when quiet.
    public var pollInterval: TimeInterval {
        (answer?.isAwaitingReply == true || !keptMessages.isEmpty) ? Self.awaitingInterval : Self.quietInterval
    }

    /// Whether the node has read the conversation yet: until it has, the screen says it is being read, never "nothing written".
    public var isBeingRead: Bool { answer != nil && answer?.readAt == nil }

    // MARK: The thread

    /// The messages the owner wrote in this conversation that it does not hold yet, in the order they were written: those the node has not taken, kept on this device, and those it
    /// has taken whose conversation has not been read since. Once the conversation holds one, it is shown from the conversation, in the same place.
    public var keptMessages: [PendingMessage] {
        let known = Set((answer?.entries ?? []).map(\.id))
        let written = outbox.entries(org: org, team: team, talkWith: talkWith) + outbox.taken(org: org, team: team, talkWith: talkWith)
        return written.filter { !known.contains($0.id) }.sorted { $0.createdAt < $1.createdAt }
    }

    /// What the conversation holds, oldest first, then the messages kept here: the order of a chat, the newest entry last.
    public var thread: [ThreadEntry] {
        (answer?.entries ?? []).map { ThreadEntry(content: .item($0)) } + keptMessages.map { ThreadEntry(content: .kept($0)) }
    }

    /// The id of the newest entry the node holds, which a read mark names (never a message that is only kept on this device: the node does not have it).
    public var newestHeldEntryID: String? { answer?.entries.last?.id }

    /// How many of the newest entries show before the owner asks for the earlier ones.
    public static let shownAtFirst = 8

    /// Whether the owner has asked for the whole conversation; it stays so while this screen is open.
    public private(set) var isAllShown = false

    /// How many of the oldest entries are folded away: none once the whole conversation was asked for.
    public var hiddenCount: Int { isAllShown ? 0 : max(0, thread.count - Self.shownAtFirst) }

    /// What is drawn: the newest entries, which are the thread but for the folded ones at its top.
    public var shownThread: [ThreadEntry] { Array(thread.suffix(thread.count - hiddenCount)) }

    /// Unfolds the earlier entries.
    public func showAll() { isAllShown = true }

    /// What is said above the box while the node says a reply is awaited; nothing otherwise.
    public var waitingLine: String? { answer?.isAwaitingReply == true ? Ja.Talk.waitingFor(label) : nil }

    /// Where a message of the owner's stands, in the glossary's words: the node's state for one that has not been delivered, nothing for a delivered one (it shows as
    /// written) but "no reply yet" when it has waited a day, and the client's leg for one that is kept here.
    public func stateLine(of entry: ThreadEntry) -> String? {
        switch entry.content {
        case .kept(let pending): return keptLine(pending)
        case .item(.message(let id, let at, _, let state, _)):
            switch state {
            case .queued: return answer?.state == .away ? Ja.Talk.Message.queuedAway(label) : Ja.Talk.Message.queued(label)
            case .expired, .refused: return nil
            case .unknown: return Ja.Talk.Message.unknown
            case .delivered:
                let isAnswered = (answer?.entries ?? []).contains { entry in
                    switch entry {
                    case .reply(let reply): reply.inReplyTo.contains(id)
                    case .held(_, _, let answered): answered.contains(id)
                    case .message: false
                    }
                }
                let hasWaitedADay = now().timeIntervalSince(at.date) > Self.noReplyAfter
                return isAnswered || !hasWaitedADay ? nil : Ja.Talk.noReplyYet
            }
        case .item: return nil
        }
    }

    /// What a message the node refused or let expire says: the lead and the one sentence of its cause in the glossary's words, never the node's own, and the one next step it
    /// has. A message that is neither has none.
    public func refusalLine(of entry: ThreadEntry) -> RefusalLine? {
        guard case .item(.message(let id, _, _, let state, let reason)) = entry.content else { return nil }
        let refusal: MessageRefusal
        switch state {
        case .expired: refusal = .expired
        case .refused: refusal = MessageRefusal(said: reason)
        case .queued, .delivered, .unknown: return nil
        }
        return RefusalLine(messageID: id, refusal: refusal, sentence: Ja.Talk.Refusal.line(refusal, on: ownDevice))
    }

    /// Puts the words of a message the node refused or let expire back into the composer, in front of what has been written since, as a new message to read and send. Nothing is
    /// kept and the message the node holds stays as the record of what happened. Not while a message is being signed, as for `discard`.
    @discardableResult
    public func writeAgain(_ messageID: String) -> Bool {
        guard !isSigning, let entry = thread.first(where: { $0.id == messageID }), case .item(.message(_, _, let text, _, _)) = entry.content,
            refusalLine(of: entry) != nil
        else { return false }
        putBack(text)
        return true
    }

    private func putBack(_ words: String) {
        draft = draft.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty ? words : "\(words)\n\n\(draft)"
    }

    private func keptLine(_ pending: PendingMessage) -> String {
        if let failure = pending.failure, failure.isUnreachable { return Ja.Talk.Kept.unreachable }
        if let failure = pending.failure, failure.isFinal { return Ja.Talk.Kept.failed(failure.reason) }
        guard pending.failure != nil || pending.nextAttemptAt != nil else { return Ja.Talk.Kept.sending }
        let seconds = pending.nextAttemptAt.map { WireNumber.rounded($0.timeIntervalSince(now()), .up) } ?? 0
        return Ja.Talk.Kept.retrying(nextInSeconds: max(seconds, 0))
    }

    // MARK: Writing

    /// What is wrong with the words as they stand, or nothing: the screen says why a message cannot be sent before anything is signed.
    public var textProblem: MessageError? {
        let trimmed = MessageBody.trimmed(draft)
        return trimmed.isEmpty ? nil : MessageBody.problem(in: trimmed)
    }

    /// The words come near the limit: from here the composer counts them against it, and before it says nothing.
    public var isNearCharacterLimit: Bool { characterCount >= Self.characterLimit * 9 / 10 }

    public var canSend: Bool {
        signer != nil && !isSigning && !MessageBody.trimmed(draft).isEmpty && textProblem == nil
    }

    /// Signs what is written (Face ID, in the app), keeps it in the outbox, empties the composer when it still holds what was signed (blank space apart), and has the outbox send it.
    /// A message that could not be signed or kept leaves the words where they are, and says why.
    public func send() async {
        guard let signer, canSend else { return }
        // Whatever else writes the draft (voice input) stops first, so that what is signed is what is in the composer, and nothing comes into it meanwhile.
        willSign?()
        sendFailure = nil
        isSigning = true
        defer { isSigning = false }
        let written = draft
        do {
            let signed = try await signer.sign(DraftMessage(org: org, team: team, talkWith: talkWith, agentLabel: label, text: written))
            try outbox.keep(PendingMessage(signed: signed, agentLabel: label, createdAt: now()))
            // Words that were put in the composer while Face ID was asked are the owner's, not the signed ones: they stay. Blank space is not words: the
            // message is signed trimmed, so a composer that differs from what was written only by it holds nothing that was not sent.
            if MessageBody.isIdentical(MessageBody.trimmed(draft), MessageBody.trimmed(written)) { draft = "" }
        } catch {
            // A confirmation that was cancelled is no failure: the words stay in the composer and nothing is said.
            if SigningFailure.isCancelled(error) { return }
            sendFailure = Self.words(for: error)
            if case NodeError.sessionExpired = error { needsSignIn = true }
            return
        }
        await outbox.flush()
        await refresh()
    }

    /// Lets go of a kept message the node refused for good: its words come back to the composer, in front of what has been written since. Not while a message
    /// is being signed: the composer is the one that is signed, and words put in front of it would be sent with it or cleared with it.
    @discardableResult
    public func discard(_ id: String) -> Bool {
        guard !isSigning, let kept = outbox.entries(org: org, team: team, talkWith: talkWith).first(where: { $0.id == id }), outbox.discard(id) else { return false }
        putBack(kept.text)
        return true
    }

    /// Sends a kept message again, the same signed message, now.
    public func sendAgain(_ id: String) async {
        await outbox.sendAgain(id)
        await refresh()
    }

    static func words(for error: Error) -> String {
        switch error {
        case MessageError.hiddenCharacter: Ja.Talk.Composer.hidden
        case MessageError.textTooLong: Ja.Talk.Composer.tooLong
        case OutboxError.notKept: Ja.Talk.Kept.notKept
        case let failure as SigningFailure: failure.words ?? ""
        case NodeError.sessionExpired, NodeError.notSignedIn: Ja.Talk.Composer.signInEnded
        default: DeskStore.reason(error)
        }
    }
}
