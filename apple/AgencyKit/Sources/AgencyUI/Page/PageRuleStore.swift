#if canImport(WebKit)
import Foundation
import WebKit

/// The compiled list of `PageRules`, once. `nil` when WebKit cannot compile it (or the list cannot be written): the caller makes no view then, and the page draws with its scripts off.
@MainActor
enum PageRuleStore {
    static let identifier = "agency-page-rules"
    private static var compiling: Task<WKContentRuleList?, Never>?

    static func list() async -> WKContentRuleList? {
        if compiling == nil {
            compiling = Task { @MainActor in
                guard let json = PageRules.json else { return nil }
                return try? await WKContentRuleListStore.default().compileContentRuleList(forIdentifier: identifier, encodedContentRuleList: json)
            }
        }
        return await compiling?.value
    }
}
#endif
