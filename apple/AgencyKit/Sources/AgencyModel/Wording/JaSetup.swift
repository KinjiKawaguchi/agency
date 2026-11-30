import AgencyKit
import Foundation

extension Ja {
    /// The first screen of the app, before there is a home node: where its address is entered.
    public enum Setup {
        public static let prompt = "ホームノードのアドレスを入力してください。次の画面でサインインします。"
        /// An example of an address, as written in the field; not a sentence.
        public static let example = "node.example.com"
        public static let connect = "接続する"

        /// Why an address was not taken, in words for the person who typed it.
        public static func problem(_ error: HomeNodeURLError) -> String {
            switch error {
            case .empty: "ホームノードのアドレスを入力してください。"
            case .invalid: "このアドレスは正しくありません。"
            case .unsupportedScheme: "https のアドレスを入力してください。"
            case .hasCredentials: "アドレスには、ユーザー名やパスワードを含めないでください。"
            case .insecureRemoteHost: "https を使ってください。http が使えるのは、このマシンと .local の名前だけです。"
            }
        }
    }
}
