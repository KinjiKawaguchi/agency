import Foundation
@testable import AgencyUI

/// What the content blocker's list for a page must do with each address, judged as the blocker judges it: every rule whose filter matches the address is applied in order, a `block` blocks and an
/// `ignore-previous-rules` lets it through again. `failures` lists each address answered otherwise and each way the list is not one WebKit can compile.
enum PageRulesCases {
    /// An address and whether the list lets it load.
    static let cases: [(url: String, isAllowed: Bool)] = [
        ("agency-page://relay/frame/page.html", true),
        ("agency-page://relay/frame/page.js", true),
        ("data:text/html,x", true),
        ("data:image/png;base64,AAAA", true),
        ("blob:agency-page://relay/0e1d", true),
        // The blocker's filters ignore case, so these load by the list and are answered `404` by the relay's handler.
        ("agency-page://relay/frame/PAGE.JS", true),
        ("agency-page://relay/frame/Page.html", true),
        ("agency-page://relay/frame/page.js?q=1", false),
        ("agency-page://relay/frame/page.jsx", false),
        ("agency-page://relay/frame/page.json", false),
        ("agency-page://relay/frame/pageXjs", false),
        ("agency-page://relay/frame/page.htm", false),
        ("agency-page://relay/frame/x", false),
        ("agency-page://relay/", false),
        ("agency-page://relay2/frame/page.js", false),
        ("agency-page://other/frame/page.js", false),
        ("xagency-page://relay/frame/page.js", false),
        ("https://relay/frame/page.js", false),
        ("https://example.com/", false),
        ("http://127.0.0.1:80/x", false),
        ("ws://example.com/", false),
        ("about:blank", false),
        ("about:srcdoc", false),
        ("file:///etc/hosts", false),
        ("ftp://example.com/", false),
    ]

    static func isAllowed(_ url: String, by rules: [PageRules.Rule]) -> Bool {
        var isAllowed = true
        for rule in rules {
            guard let pattern = try? NSRegularExpression(pattern: rule.trigger.filter, options: .caseInsensitive),
                  pattern.firstMatch(in: url, range: NSRange(url.startIndex..., in: url)) != nil else { continue }
            if rule.action.type == PageRules.block { isAllowed = false }
            if rule.action.type == PageRules.allow { isAllowed = true }
        }
        return isAllowed
    }

    static func failures(rules: [PageRules.Rule], json: String?) -> [String] {
        var failures = cases.compactMap { isAllowed($0.url, by: rules) == $0.isAllowed ? nil : "\($0.url): \($0.isAllowed ? "blocked" : "let through")" }
        // The blocker's regular expressions have no alternation and no groups: a filter with one does not compile.
        failures += rules.map(\.trigger.filter).filter { $0.contains("|") || $0.contains("(") || $0.contains(")") }.map { "a filter that does not compile: \($0)" }
        // The list is read back from its text, as the blocker reads it, and is what the rules say.
        if let json, let data = json.data(using: .utf8), let read = try? JSONDecoder().decode([PageRules.Rule].self, from: data) {
            if read != rules { failures.append("the text is not the rules") }
        } else {
            failures.append("the list cannot be written or read back")
        }
        if rules.first != PageRules.Rule(filter: ".*", action: PageRules.block) { failures.append("the block is not the first rule") }
        let files = rules.filter { $0.trigger.filter.hasPrefix("^agency-page://") }
        if files.count != PageRelayFiles.types.count { failures.append("one rule per file of the relay: \(files.count) rules for \(PageRelayFiles.types.count) files") }
        return failures
    }
}
