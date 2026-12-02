import Foundation

/// What keeps a mock's page from doing anything (`docs/protocol.md`, "Mocks", "On Apple platforms"): the strings the web views are configured with, kept in one place so a
/// test can read each of them. The page is the author's and is never trusted: it is taken through `MockTakeOut` and drawn only in a web view made with these.
public enum MockSandbox {
    /// The Content Security Policy the page is drawn under: nothing is fetched but what the page carries in itself.
    public static let policy = "default-src 'none'; style-src 'unsafe-inline'; img-src data:; font-src data:; form-action 'none'; base-uri 'none'"

    /// The `meta` elements put first in the page's `head`: the policy, and no prefetch of a name.
    public static let policyMeta = #"<meta http-equiv="Content-Security-Policy" content="\#(policy)">"#
    public static let prefetchMeta = #"<meta http-equiv="x-dns-prefetch-control" content="off">"#

    /// The rules of the web view's content blocker: every load is blocked, and then a `data:` load is let through again (the images and the fonts a page carries in itself). The
    /// web views of the app that draw a page, or take it apart, have this list, so that nothing is fetched even if a rule above were missed.
    public static let blockEverythingButData = """
    [{"trigger":{"url-filter":".*"},"action":{"type":"block"}},{"trigger":{"url-filter":"^data:"},"action":{"type":"ignore-previous-rules"}}]
    """

    /// Elements the take-out removes, by local name in lower case (an SVG's `animateMotion` is read as `animatemotion`): what loads, navigates, embeds, submits or runs
    /// without a script (SVG's animation elements can set an `href`).
    public static let removedElements: [String] = [
        "link", "base", "script", "iframe", "frame", "object", "embed", "form", "animate", "animatemotion", "animatetransform", "set", "discard",
    ]

    /// Attributes the take-out removes from every element, by name in lower case (`xlink:href` and any other prefixed `href` too).
    public static let removedAttributes: [String] = ["href", "action", "formaction", "ping"]

    /// How long a page has to be taken apart before the frame says its fallback instead, and how many passes the take-out may make at most (the same number on every client): if the third still takes something out, the page is not drawn.
    public static let takeOutTimeout: Duration = .seconds(5)
    public static let maxPasses = 3
}
