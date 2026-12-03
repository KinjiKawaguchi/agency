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

        /// The word of a state.
        public static func state(_ state: UnitMember.State) -> String { Icon.word(state.mark) }
    }
}
