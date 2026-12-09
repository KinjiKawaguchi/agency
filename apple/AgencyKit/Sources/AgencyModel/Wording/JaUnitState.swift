import Foundation

extension Ja {
    /// The 状態 tab of a unit's page: the words are the web's (`i18n/ja/unitState.ts`). The words of an agent's three states are `Ja.Icon.word` of its mark (作業中, 待機中,
    /// 起動していません), the same on the Talk screen and the web.
    public enum UnitState {
        public static let title = "いまの動き"

        public enum Agents {
            public static let title = "エージェント"
            public static let none = "状態を返すエージェントは、いません。"
            public static let unreadable = "状態は読めません"
            public static func since(_ time: String) -> String { "\(time) から" }
        }

        /// The one line an event of the stream is told in (`flow` of the web's `unitState`): the words of its kinds, which the page of a member lists under its recent activity.
        public enum Flow {
            public static func from(_ from: String, _ to: String) -> String { "\(from) → \(to)" }
            public static let messageTo = "にメッセージ"
            public static func added(_ ref: String) -> String { "\(ref) を足しました" }
            public static func addedFor(_ ref: String, _ who: String) -> String { "\(ref) を足しました（担当 \(who)）" }
            public static func changed(_ ref: String, _ from: String, _ to: String) -> String { "\(ref) が \(from) → \(to)" }
            public static func opened(_ ref: String) -> String { "\(ref) を出しました" }
            public static func merged(_ ref: String) -> String { "\(ref) をマージしました" }
        }

        /// The word of a state.
        public static func state(_ state: UnitMember.State) -> String { Icon.word(state.mark) }
    }
}
