import Foundation

extension Ja {
    /// What stands under a request's mock while its page is made ready and when it could not be drawn: the author's words stand in the frame meanwhile and afterwards.
    public enum Mock {
        public static let preparing = "モックを準備しています"

        public static func failed(_ reason: MockFrameState.Reason) -> String {
            "モックを表示できませんでした。\(why(reason))作者の説明を代わりに表示しています。"
        }

        /// The line under the frame for a state, or `nil` when the page is what is drawn.
        public static func notice(for state: MockFrameState) -> String? {
            switch state {
            case .preparing: preparing
            case .page: nil
            case .fallback(let reason): failed(reason)
            }
        }

        private static func why(_ reason: MockFrameState.Reason) -> String {
            switch reason {
            case .takeOutFailed: "ページを安全な形に整えられませんでした。"
            case .couldNotLoad: "ページを読み込めませんでした。"
            case .navigated: "ページが別の場所へ移ろうとしたので、止めました。"
            }
        }
    }
}
