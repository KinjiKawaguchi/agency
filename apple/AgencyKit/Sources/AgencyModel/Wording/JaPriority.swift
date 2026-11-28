import AgencyAPI
import Foundation

extension Ja.Tickets {
    /// Setting a ticket's priority, in the web client's words (`tickets.set` in `web/src/i18n/ja/tickets.ts`, `desk.tray.priorityRefusals` and
    /// `desk.recent.priority*` in `ja/desk.ts`).
    public static let setPriority = "優先度を決める"
    public static let clearPriority = "外す(エピックのものに従う)"
    public static func pickFor(_ title: String) -> String { "\(title) の優先度" }
    public static func notSent(_ reason: String) -> String { "優先度を送れませんでした: \(reason)" }
    public static let alreadyKept = "このチケットの優先度は、まだ送っている途中です。"

    /// What a pick is called: the priority's name, or that it has none.
    public static func choiceLabel(_ choice: PriorityChoice) -> String {
        switch choice {
        case .highest: priority(.highest)
        case .high: priority(.high)
        case .medium: priority(.medium)
        case .low: priority(.low)
        case .deferred: priority(.deferred)
        case .clear: "優先度なし"
        }
    }

    /// An entry of the menu that offers the picks.
    public static func menuEntry(_ choice: PriorityChoice) -> String { choice == .clear ? clearPriority : choiceLabel(choice) }

    /// What the sending tray says was chosen.
    public static func chosePriority(_ label: String) -> String { "優先度: \(label)" }

    /// A refusal of a priority that the app has words for: the team's harness cannot take one (404), only the team's owner may set one (403),
    /// and a newer decision for the ticket was already applied (400, in the node's words of `docs/protocol.md`). Any other refusal is shown as the
    /// node said it.
    public static func refusal(status: Int?, reason: String) -> String? {
        switch status {
        case 404: "このチームのハーネスは、まだ優先度を受け付けません。"
        case 403: "優先度を決められるのは、チームの既定の回答者だけです。"
        case 400 where reason.contains("newer decision"): "このチケットには、より新しい決定がすでに適用されています。"
        default: nil
        }
    }

    /// The decision log's row for a priority.
    public static func loggedSet(ticket: String, priority: String) -> String { "\(ticket) の優先度を「\(priority)」にしました。" }
    public static func loggedCleared(ticket: String) -> String { "\(ticket) の優先度を外しました。" }
}
