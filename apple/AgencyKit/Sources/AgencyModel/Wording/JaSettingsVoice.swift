import Foundation

extension Ja.Settings {
    /// The voice row of the settings: whether voice input is on, the language, and where the audio is turned into words. The words are the web's where the web says the same
    /// (`settingsScreen.voice`); what is said of where the audio is heard is this app's own, because the recognizer here is the system's and not a browser's.
    public enum Voice {
        public static let use = "声で入力"
        public static let language = "話す言語"
        public static let agree = "同意する"
        public static let agreed = "この言語について、同意しました。"
        public static let withdraw = "同意を取り消す"
        public static let unavailable = "話した言葉を、文字にできません。入力は続けられます。"
        public static let onDevice = "話した言葉を、外へ送らず、この iPhone や Mac の中で文字にします。"
        public static let note = "この言語は、話した言葉を文字にするため、Apple のサーバーへ送ります。音声が Agency に届くことはなく、メッセージを送るまで何も送られません。"
    }
}
