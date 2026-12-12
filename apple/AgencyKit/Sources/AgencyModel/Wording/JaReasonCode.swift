import AgencyAPI

extension Ja {
    /// Why a node could not read another node, as each code of the protocol's list says it: the web's words (`app.reasonCodes` of `i18n/ja/shell.ts`, `docs/glossary.md` "Reason code").
    /// Each stands alone after the screen's own line, which says nothing of the cause when a code is given.
    public enum ReasonCodes {
        public static func words(_ code: ReasonCode) -> String {
            switch code {
            case .couldNotReach: "このノードは、チームのノードから答えを得られませんでした。"
            case .refused: "チームのノードがエラーを返しました。"
            case .notServed: "チームのノードは、求めたものを提供していません。"
            case .badAnswer: "チームのノードが返した答えは、使えませんでした。"
            case .notAsked: "このノードは、まだチームのノードに問い合わせていません。"
            case .unknown: "理由は分かりません。"
            }
        }
    }
}
