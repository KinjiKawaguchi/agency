import AgencyProtocol
import Foundation

/// `GET /api/orgs/<org>/teams/<team>/activity?since=<time>` (`docs/protocol.md`, "Activity"): what moved in a team since a time, oldest first. It is read tolerantly, as the web reads it
/// (`web/src/api/activityAnswers.ts`): an event of a kind this app does not know, or one that is malformed, is left out and does not spoil the rest, since the feed of a team is read all day
/// and should keep working when the node learns a new kind of event.
public struct Activity: Decodable, Equatable, Sendable {
    public let org: String
    public let team: String
    public let generatedAt: Instant
    /// The events the app knows, oldest first; events at the same time keep the order the node gave.
    public let events: [ActivityEvent]
    /// `limit` cut the list: there are events after the last one, which a read with `since` set to its `at` returns.
    public let isTruncated: Bool

    private enum CodingKeys: String, CodingKey { case org, team, generatedAt, events, truncated }

    public init(from decoder: any Decoder) throws {
        let container = try decoder.container(keyedBy: CodingKeys.self)
        org = try container.decode(String.self, forKey: .org)
        team = try container.decode(String.self, forKey: .team)
        generatedAt = try container.decode(Instant.self, forKey: .generatedAt)
        let known = try container.decode([ActivityEvent.Candidate].self, forKey: .events).compactMap(\.event)
        events = known.enumerated().sorted { ($0.element.at, $0.offset) < ($1.element.at, $1.offset) }.map(\.element)
        isTruncated = try container.decodeIfPresent(Bool.self, forKey: .truncated) ?? false
    }

    public init(org: String, team: String, generatedAt: Instant, events: [ActivityEvent], isTruncated: Bool = false) {
        self.org = org
        self.team = team
        self.generatedAt = generatedAt
        self.events = events
        self.isTruncated = isTruncated
    }
}

/// One thing that happened, at the time it happened (a status change: when the runtime first saw it). `id` is unique in an answer and stable across answers, so a client that asks again
/// does not show an event twice.
public struct ActivityEvent: Equatable, Sendable, Identifiable {
    public enum Kind: Equatable, Sendable {
        case itemAdded(ref: String, title: String, assignee: String?, epic: String?)
        /// Both states are known ones: an event that names a state this app does not know is left out, as the web leaves it out.
        case statusChanged(ref: String, title: String, from: TicketStatus, to: TicketStatus, epic: String?)
        case prOpened(ref: String, title: String, by: String?, issue: String?, epic: String?)
        case prMerged(ref: String, title: String, by: String?, issue: String?, epic: String?, leadSeconds: Int?)
        /// One agent wrote to another: never the body, `summary` is the sender's own short label and may be empty.
        case message(from: String, to: String, summary: String)
    }

    public let id: String
    public let at: Instant
    public let kind: Kind

    public init(id: String, at: Instant, kind: Kind) {
        self.id = id
        self.at = at
        self.kind = kind
    }

    /// An event as it is read: `nil` for a kind this app does not know and for one that is malformed.
    struct Candidate: Decodable {
        let event: ActivityEvent?

        init(from decoder: any Decoder) throws {
            guard let kind = try? decoder.container(keyedBy: Fields.self).decode(String.self, forKey: .kind) else {
                event = nil
                return
            }
            switch kind {
            case "itemAdded": event = (try? Added(from: decoder))?.event
            case "statusChanged": event = (try? Changed(from: decoder))?.event
            case "prOpened": event = (try? Opened(from: decoder))?.event
            case "prMerged": event = (try? Merged(from: decoder))?.event
            case "message": event = (try? Said(from: decoder))?.event
            default: event = nil
            }
        }

        private enum Fields: String, CodingKey { case kind }

        /// A text the node left empty is no text, as a text it left out.
        private static func present(_ text: String?) -> String? { text.flatMap { $0.isEmpty ? nil : $0 } }

        private static func event(_ id: String, _ at: Instant, _ kind: Kind) -> ActivityEvent? {
            id.isEmpty ? nil : ActivityEvent(id: id, at: at, kind: kind)
        }

        private struct Added: Decodable {
            let id: String
            let at: Instant
            let ref: String
            @Shown var title: String
            @ShownIfPresent var assignee: String?
            let epic: String?
            var event: ActivityEvent? {
                guard !ref.isEmpty, !title.isEmpty else { return nil }
                return Candidate.event(id, at, .itemAdded(ref: ref, title: title, assignee: Candidate.present(assignee), epic: Candidate.present(epic)))
            }
        }

        private struct Changed: Decodable {
            let id: String
            let at: Instant
            let ref: String
            @Shown var title: String
            let from: TicketStatus
            let to: TicketStatus
            let epic: String?
            var event: ActivityEvent? {
                guard !ref.isEmpty, !title.isEmpty, from != .unknown, to != .unknown else { return nil }
                return Candidate.event(id, at, .statusChanged(ref: ref, title: title, from: from, to: to, epic: Candidate.present(epic)))
            }
        }

        private struct Opened: Decodable {
            let id: String
            let at: Instant
            let ref: String
            @Shown var title: String
            @ShownIfPresent var by: String?
            let issue: String?
            let epic: String?
            var event: ActivityEvent? {
                guard !ref.isEmpty, !title.isEmpty else { return nil }
                return Candidate.event(id, at, .prOpened(ref: ref, title: title, by: Candidate.present(by), issue: Candidate.present(issue), epic: Candidate.present(epic)))
            }
        }

        private struct Merged: Decodable {
            let id: String
            let at: Instant
            let ref: String
            @Shown var title: String
            @ShownIfPresent var by: String?
            let issue: String?
            let epic: String?
            let leadSeconds: Int?
            var event: ActivityEvent? {
                guard !ref.isEmpty, !title.isEmpty else { return nil }
                // A time that is negative is no lead time.
                let lead = leadSeconds.flatMap { $0 >= 0 ? $0 : nil }
                return Candidate.event(
                    id, at, .prMerged(ref: ref, title: title, by: Candidate.present(by), issue: Candidate.present(issue), epic: Candidate.present(epic), leadSeconds: lead)
                )
            }
        }

        private struct Said: Decodable {
            let id: String
            let at: Instant
            @Shown var from: String
            @Shown var to: String
            @Shown var summary: String
            var event: ActivityEvent? {
                guard !from.isEmpty, !to.isEmpty else { return nil }
                return Candidate.event(id, at, .message(from: from, to: to, summary: String(summary.prefix(120))))
            }
        }
    }
}
