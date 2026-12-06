import Foundation

extension Ja {
    /// The decisions kept on the device and sent in the background (agency#447), and the messages kept the same way: the words of one that did not get
    /// through. The reason of a failure is shown as the node or the network gave it, never reworded.
    public enum Outbox {
        public static let sendAgain = "再送信"
        public static let discard = "破棄"
        /// The decision was signed but could not be written to the device, so it was not accepted and nothing was sent.
        public static let notKept = "このアプリに決定を残せなかったため、送っていません。もう一度お試しください。"
        /// A kept decision on its way to the node, and one that waits for its next try.
        public static let sending = "送信中…"
        public static func retrying(nextInSeconds seconds: Int) -> String {
            if seconds <= 1 { return "まだ送れていません。まもなく再送します。" }
            return "まだ送れていません。次の再送は " + (seconds < 60 ? "1 分以内" : "\((seconds + 30) / 60) 分後") + " です。"
        }
        /// What a decision says when it could not be signed because the sign-in ended: nothing was signed, kept or sent, so it does not promise a send (the web's
        /// `decided.signInEnded` is for a decision that is kept and waits). The first sentence is the web's.
        public static let signInEndedUnsent = "サインインが切れています。何も送っていません。サインインし直して、もう一度決定してください。"
    }
}
