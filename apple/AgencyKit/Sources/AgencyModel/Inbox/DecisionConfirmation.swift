import AgencyAPI
import Foundation
import Observation

/// Where the owner's choice about the confirmation before deciding is kept: on this device, whatever home node it is on, and never sent.
public protocol DecisionConfirmationStorage: Sendable {
    /// `nil` when the owner has not chosen: the confirmation is asked for.
    func load() -> Bool?
    func save(_ isRequired: Bool)
}

/// Nothing is kept: for tests and renderings.
public struct NoDecisionConfirmationStorage: DecisionConfirmationStorage {
    public init() {}
    public func load() -> Bool? { nil }
    public func save(_ isRequired: Bool) {}
}

/// Whether the owner is asked to confirm before a decision is signed and sent: one value, which the confirmation's own checkbox ("次回から、この確認を表示しない") and the
/// settings' row ("決める前の確認") both set and either can set back. It starts as "asked": the first decision is confirmed.
@MainActor
@Observable
public final class DecisionConfirmation {
    public private(set) var isRequired: Bool
    @ObservationIgnored private let storage: any DecisionConfirmationStorage

    public init(storage: any DecisionConfirmationStorage = NoDecisionConfirmationStorage()) {
        self.storage = storage
        isRequired = storage.load() ?? true
    }

    public func set(isRequired: Bool) {
        guard isRequired != self.isRequired else { return }
        self.isRequired = isRequired
        storage.save(isRequired)
    }
}

/// What the confirmation says before a decision is signed and sent: the request, and what is about to be sent, so that the owner sees it once more.
public struct ConfirmationSummary: Equatable, Sendable {
    public let title: String
    public let place: String
    /// "「X」を選びました。" for a decision, or that only a comment is sent.
    public let line: String
    /// What was written with it, when something was.
    public let note: String?

    public init(item: DeskItem, reply: DeskReply) {
        title = item.request.title
        place = Ja.Paper.team(org: item.org, team: item.team)
        switch reply {
        case .choose(let optionKey, let note):
            let label = item.request.options.first { $0.key == optionKey }?.text
            line = label.map(Ja.InboxItem.chose) ?? ""
            self.note = Self.nonEmpty(note)
        case .answer(let text):
            line = ""
            note = Self.nonEmpty(text)
        case .comment(let text):
            line = Ja.InboxItem.commentOnly
            note = Self.nonEmpty(text)
        }
    }

    private static func nonEmpty(_ text: String) -> String? {
        text.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty ? nil : text
    }
}
