extension Ja {
    /// Who may write to a team's agents, on the unit's 状態 tab (`web/src/i18n/ja/teamTalk.ts`; `TalkCustodyWordsTieTests` holds the two together).
    public enum TalkCustody {
        public static let title = "エージェントに書けるブラウザやアプリ"
        public static let orgSaysNothing = "組織はまだ決めていません。チームのノードの設定に従います。"
        public static let hardwareOnly = "鍵をハードウェアに置くブラウザやアプリだけ。"
        public static let browsersToo = "鍵をハードウェアに置くアプリに加えて、ブラウザからも。"
        public static let letBrowsers = "ブラウザからも書けるようにする"
        public static let onlyHardware = "ハードウェアだけにする"
        public static let browserCaution = "あなたのブラウザと同じマシンでエージェントが動いているときは、ブラウザを許可しないでください。そのマシンのプログラムは、ブラウザの鍵を読めることがあります。"
        public static let waitingBrowsers = "組織の鍵の署名を待っています。署名されると、ブラウザからも書けます。"
        public static let waitingHardware = "組織の鍵の署名を待っています。署名されると、ハードウェアからだけになります。"
        public static let notChanged = "変更できませんでした。"
        public static let busy = "ノードが混み合っています。少しして、もう一度試してください。"
    }
}
