import Foundation

extension Ja.Talk {
    /// The question before the first speech leaves the device: the words of the settings sample, with this app's device in place of the browser and Apple as the
    /// company.
    public enum VoiceConsent {
        public static let title = "音声をAppleに送りますか？"
        public static func about(_ device: String) -> String { "\(device)の音声認識を使います。話した音声はAppleに送られ、文字になって入力欄に入ります。" }
        public static let cancel = "キャンセル"
        public static let agree = "同意してオンにする"
        /// What the picture shows, for who does not see it.
        public static let picture = "話した音声がAppleに送られ、文字になって入力欄に戻ってくるところ。"
        public static let said = "10時に集合"
        public static func here(_ device: String) -> String { "この\(device)" }
        public static let speech = "音声"
        public static let text = "文字"
        /// One letter, for the text that comes back.
        public static let letter = "あ"
        public static let company = "Apple"
    }
}
