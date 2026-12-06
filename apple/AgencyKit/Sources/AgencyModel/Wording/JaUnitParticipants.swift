import AgencyAPI
import Foundation

extension Ja {
    /// The participants of a unit on its 状態 tab: the words are the web's (`i18n/ja/unitParticipants.ts`). The failure of a team and the notice of a copy that could not be renewed are
    /// the words the desk already says (`Ja.Loading`, `Ja.Desk`).
    public enum UnitParticipants {
        public static let title = "メンバー"
        public static let none = "この単位のチームに、メンバーの記載はありません。"

        /// The name of a lane: what the participants in it are doing for the viewer.
        public static func lane(_ presence: Presence) -> String {
            switch presence {
            case .needsYou: "あなたの返信待ち"
            case .working: "作業中"
            case .waiting: "待ち"
            case .idle: "待機中"
            case .away: "離席"
            }
        }

        public static func since(_ time: String) -> String { "\(time) から" }
        public static func summary(working: Int, total: Int) -> String { "メンバー \(total) 人のうち \(working) 人が作業中です。" }
        public static func waitingOnYou(_ count: Int) -> String { "メンバー \(count) 人があなたの返事を待っています。" }

        /// The subject of a team that could not be read, in the sentence 「このチームを読み込めませんでした: <理由>」.
        public static let thisTeam = "このチーム"

        public enum Blocked {
            public static let title = "止まっている仕事"
            public static let unassigned = "担当なし"
            public static func since(_ when: String) -> String { "\(when) から" }
            public static func more(_ count: Int) -> String { "あと \(count) 件を表示" }

            /// Why the work cannot move; nothing for a reason a newer node names, which is not guessed at.
            public static func reason(_ reason: BlockedReason) -> String? {
                switch reason {
                case .needsDecision: "返信待ち"
                case .external: "外部の対応待ち"
                case .waitingOnPrevious: "先行する仕事待ち"
                case .timeOrEquipment: "時間か機材待ち"
                case .unknown: nil
                }
            }
        }
    }
}
