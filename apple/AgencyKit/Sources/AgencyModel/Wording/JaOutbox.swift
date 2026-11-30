import Foundation

extension Ja {
    /// The decisions kept on the device and sent in the background (agency#447), and the messages kept the same way: the words of one that did not get
    /// through. The reason of a failure is shown as the node or the network gave it, never reworded.
    public enum Outbox {
        public static let sendAgain = "もう一度送る"
        public static let discard = "破棄"
        /// The decision was signed but could not be written to the device, so it was not accepted and nothing was sent.
        public static let notKept = "このアプリに決定を残せなかったため、送っていません。もう一度お試しください。"
        public static let signInEnded = "サインインが切れています。サインインし直すと、続きを送ります。"
    }
}
