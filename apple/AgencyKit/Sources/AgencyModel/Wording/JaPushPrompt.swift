import Foundation

extension Ja {
    /// The one-line explanation shown before the system asks for permission to notify (`PushPromptPolicy`).
    public enum PushPrompt {
        public static let title = "通知を受け取りますか？"
        public static let message = "あなた宛てのリクエストが届いたときに、Agency が通知できます。"
        public static let turnOn = "オンにする"
        public static let notNow = "あとで"
    }
}
