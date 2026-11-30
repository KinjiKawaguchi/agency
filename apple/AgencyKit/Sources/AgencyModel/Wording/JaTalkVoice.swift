import Foundation

extension Ja.Talk {
    /// Voice input in the composer: the words say what is true of where the audio goes and that nothing is sent by it.
    public enum Voice {
        public static let japanese = "日本語"
        public static let english = "English"
        public static let start = "声で入力"
        public static let stop = "入力をとめる"
        public static let language = "声の言語"
        public static let listening = "聞き取り中です。聞き取った言葉は入力欄に入ります。送る前に読んで、直してください。"
        public static let heard = "聞き取り中:"
        public static let denied = "マイクまたは音声認識が許可されていません。設定アプリで許可すると、声で入力できます。文字では、これまでどおり入力できます。"
        public static let consent = "この言語は、端末の中では聞き取れません。続けると、音声が Apple のサーバーに送られて文字になります。Agency は音声を保存も送信もしません。"
        public static let consentContinue = "続ける"
        public static let consentCancel = "やめる"
        public static let languageNotSupported = "この言語では、声で入力できません。文字では入力できます。"
        public static let notAvailableNow = "いまは声で入力できません。しばらくしてからもう一度お試しください。"
        public static let noSpeech = "声が聞こえませんでした。"
        public static let interrupted = "ほかのアプリが音声を使っているため、聞き取りをやめました。"
        public static let failed = "聞き取れませんでした。文字では入力できます。"
    }
}
