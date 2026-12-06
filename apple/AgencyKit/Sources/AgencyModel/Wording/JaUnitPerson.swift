import Foundation

extension Ja {
    /// The page of a person or an agent opened from the unit tree: the words are the web's (`i18n/ja/unitPerson.ts`, and `person` of `unitParticipants.ts` for what the head says of
    /// their presence). `PersonPageWordsTieTests` ties each word that is built to the web's and lists the ones that are not built yet.
    public enum UnitPerson {
        public static func back(_ unit: String) -> String { "‹ \(unit)" }
        public static let notFoundTitle = "このメンバーはいません"
        public static let notFoundText = "組織にこのメンバーがいません。"
        public static let kindAgent = "エージェント"
        public static let kindPerson = "人"

        /// What the head says beside the kind: the viewer's turn or waiting on someone else, or the state their team gives (the talk's words).
        public static func word(_ word: MemberPage.Word) -> String {
            switch word {
            case .needsYou: Participants.needsYou
            case .waiting: Participants.waiting
            case .working: Talk.state("working") ?? ""
            case .idle: Talk.state("idle") ?? ""
            case .away: Talk.state("away") ?? ""
            }
        }

        /// The line beside the kind: 「エージェント · 作業中 14:03 から」.
        public static func headLine(kind: String, head: MemberPage.Head?) -> String {
            guard let head else { return kind }
            let since = head.since.map { " \(UnitState.Agents.since(JaFormat.clock($0)))" } ?? ""
            return "\(kind) · \(word(head.word))\(since)"
        }

        /// `person` of the web's `unitParticipants`.
        public enum Participants {
            public static let needsYou = "あなたの返信待ち"
            public static let waiting = "待ち"
            public static func waitingForAnswer(_ title: String) -> String { "あなたの返事を待っています: 「\(title)」" }
            public static func moreRequests(_ count: Int) -> String { "ほか \(count) 件" }
        }
    }
}
