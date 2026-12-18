import AgencyAPI
import Foundation

/// What tells one page of a request from another: its content, so that a page that is replaced by a different one (the runtime wrote the explanation again) is another page, and a page
/// that is read again unchanged is the same one. A screen keys the block that draws a page by it, so that a host made for the old page is let go and a new one is made for the new.
public struct PageKey: Hashable, Sendable {
    private let html: String
    private let fallback: String

    public init(_ page: Explanation.Page) {
        html = page.html
        fallback = page.fallback
    }
}
