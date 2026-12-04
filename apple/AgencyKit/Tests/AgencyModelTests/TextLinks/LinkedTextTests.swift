@testable import AgencyModel
import Foundation
import Testing

/// The links of authored text (`docs/apple.md`, "Links and selection"): which words are links, where they lead, and what a reader is told when the words and the target differ.
@Suite("Links in text people and agents wrote")
struct LinkedTextTests {
    /// The runs of a string as `(text, target)` pairs, so that a test reads what is a link and where it leads.
    private func runs(_ attributed: AttributedString) -> [(text: String, target: String?)] {
        attributed.runs.map { (String(attributed[$0.range].characters), $0.link?.absoluteString) }
    }

    private func links(_ attributed: AttributedString) -> [String] { runs(attributed).compactMap(\.target) }

    @Test("an https URL is a link, a javascript: string and a custom scheme stay plain text")
    func onlyHttpAndHttpsAreLinks() {
        let text = "open https://example.com/a then javascript:alert(1) and myapp://open/1 and file:///etc/passwd"
        let attributed = LinkedText.attributed(text, repository: nil)
        #expect(links(attributed) == ["https://example.com/a"])
        #expect(String(attributed.characters) == text, "the text is shown as it was written")
    }

    @Test("an http URL is a link too, and the scheme is read without regard to case")
    func httpAndCase() {
        #expect(links(LinkedText.attributed("see http://example.com and HTTPS://Example.com/x", repository: nil)) == ["http://example.com", "HTTPS://Example.com/x"])
    }

    @Test("punctuation after a URL is not part of it", arguments: [
        ("see https://example.com/a.", "https://example.com/a"),
        ("(https://example.com/a)", "https://example.com/a"),
        ("https://example.com/a, then", "https://example.com/a"),
        ("https://example.com/a。次へ", "https://example.com/a"),
        ("https://example.com/w_(x) ok", "https://example.com/w_(x)"),
    ])
    func trailingPunctuation(text: String, target: String) {
        #expect(links(LinkedText.attributed(text, repository: nil)) == [target])
    }

    @Test("a URL with a user name or a password is not a link: its host is not the one it starts with")
    func userInfoIsNotALink() {
        for text in ["https://example.com@evil.test/x", "https://user:pass@evil.test/", "https://@evil.test"] {
            #expect(links(LinkedText.attributed(text, repository: nil)).isEmpty, "\(text)")
        }
    }

    @Test("a percent-escape in the host is not a link: the reader sees one host and the system would open another", arguments: [
        "https://google.com%2Eevil.test/", "https://google.com%40evil.test/", "https://evil.test%2F.google.com/", "https://evil.test%23.google.com/",
        "https://evil.test%3F.google.com", "https://%65vil.test/", "https://example.com%/", "http://exa%6dple.com/x",
    ])
    func percentEscapesInTheHost(text: String) {
        #expect(links(LinkedText.attributed("see \(text) now", repository: nil)).isEmpty, "\(text)")
        #expect(links(LinkedText.reading(parsed(("words", text)), repository: nil)).isEmpty, "a Markdown link to \(text)")
        #expect(URL(string: text).map(LinkTarget.isOpenable) != true, "\(text)")
    }

    @Test("an authority is a host of letters, digits, dots and hyphens and an optional port, and nothing else", arguments: [
        "https://[::1]/", "https://example.com:/x", "https://example.com:80a/", "https://example.com:123456/", "https://exa_mple.com/", "https://-.test", "https://a..test/", "https://.test/",
        "https://-a.test/", "https://a-.test/",
    ])
    func oddAuthorities(text: String) {
        #expect(URL(string: text).map(LinkTarget.isOpenable) != true, "\(text)")
        #expect(links(LinkedText.attributed(text, repository: nil)).isEmpty, "\(text)")
    }

    @Test("a backslash ends the address: what is a link is what stands before it, and the host after it is not the target")
    func backslash() {
        let attributed = LinkedText.attributed("https://good.test\\@evil.test/x", repository: nil)
        #expect(links(attributed) == ["https://good.test"], "the link is the characters that are drawn as one")
        #expect(URL(string: "https://good.test\\@evil.test/x").map(LinkTarget.isOpenable) != true)
    }

    @Test("a host with a port, a trailing dot, capitals and digits stays a link, and the escapes of the path and the query stay")
    func ordinaryAuthorities() {
        for text in ["https://example.com:8080/x", "http://Example.COM./x", "https://192.168.0.1/a", "https://a-b.example.com/p%20q?x=%2F#f%23"] {
            #expect(links(LinkedText.attributed(text, repository: nil)) == [text], "\(text)")
        }
    }

    @Test("a URL with a host that is not ASCII is not a link, and a URL ends where ASCII ends")
    func nonAsciiHost() {
        #expect(links(LinkedText.attributed("https://exаmple.com/x", repository: nil)).isEmpty, "a Cyrillic а in the host")
        #expect(links(LinkedText.attributed("https://日本語.jp/", repository: nil)).isEmpty)
    }

    /// A run as the Markdown parser makes it: its words, and the address when it is a link.
    private func parsed(_ parts: (String, String?)...) -> AttributedString {
        parts.reduce(into: AttributedString()) { result, part in
            var run = AttributedString(part.0)
            run.link = part.1.flatMap { URL(string: $0) }
            result += run
        }
    }

    @Test("a Markdown link whose text looks like another URL shows the real host after it, and leads to the target")
    func markdownLinkShowsItsHost() {
        let attributed = LinkedText.reading(parsed(("https://bank.example/login", "https://evil.test/x")), repository: nil)
        let pieces = runs(attributed)
        #expect(pieces.map(\.text) == ["https://bank.example/login", " (evil.test)"])
        #expect(pieces.map(\.target) == ["https://evil.test/x", nil], "the host is words and not a link")
    }

    @Test("a Markdown link with other words shows its host too, and one whose text is its target does not")
    func markdownLinkHost() {
        #expect(runs(LinkedText.reading(parsed(("the pull request", "https://github.com/acme/app/pull/3")), repository: nil)).map(\.text) == ["the pull request", " (github.com)"])
        #expect(runs(LinkedText.reading(parsed(("https://example.com/a", "https://example.com/a")), repository: nil)).map(\.text) == ["https://example.com/a"])
    }

    @Test("a Markdown link to another scheme, or with a user name, is plain words with its target written out")
    func markdownLinkRefused() {
        for target in ["javascript:alert(1)", "myapp://x", "https://good.test@evil.test/"] {
            let attributed = LinkedText.reading(parsed(("go", target)), repository: nil)
            #expect(links(attributed).isEmpty, "\(target)")
            #expect(String(attributed.characters) == "go (\(target))", "the reader sees where it pointed: \(target)")
        }
    }

    @Test("a bare URL in the words around a Markdown link is a link, and a run that is named literal is left as it is")
    func urlsInMarkdown() {
        #expect(links(LinkedText.reading(parsed(("read https://example.com/a now", nil)), repository: nil)) == ["https://example.com/a"])
        #expect(links(LinkedText.reading(parsed(("curl https://example.com/a", nil)), repository: nil) { _ in true }).isEmpty)
    }

    @Test("a Markdown link written in a plain message is words as written, and its URL is the link")
    func plainTextKeepsMarkdownSyntax() {
        let attributed = LinkedText.attributed("[go](https://example.com/a)", repository: nil)
        #expect(String(attributed.characters) == "[go](https://example.com/a)")
        #expect(links(attributed) == ["https://example.com/a"])
    }

    @Test("owner/repo#123 is a link to GitHub, and #123 only when the team's repository is known")
    func issueReferences() throws {
        let text = "see acme/app#12 and #34 and acme/app/#5"
        #expect(links(LinkedText.attributed(text, repository: nil)) == ["https://github.com/acme/app/issues/12"])
        let repository = try #require(GitHubRepository("acme/tool"))
        #expect(links(LinkedText.attributed(text, repository: repository)) == ["https://github.com/acme/app/issues/12", "https://github.com/acme/tool/issues/34"])
    }

    @Test("a reference is not found inside a word, a URL or a number")
    func referencesNeedABoundary() throws {
        let repository = try #require(GitHubRepository("acme/tool"))
        for text in ["abc#12", "https://example.com/p#12", "#12abc", "##12", "a/b/c#1"] {
            #expect(links(LinkedText.attributed(text, repository: repository)).filter { $0.contains("github.com") }.isEmpty, "\(text)")
        }
    }

    @Test("a repository is written owner/name with the characters GitHub allows, and nothing else")
    func repositoryShape() {
        #expect(GitHubRepository("acme/app") != nil && GitHubRepository("Acme-1/app_x.y") != nil)
        for slug in ["", "acme", "acme/", "/app", "a/b/c", "acme/..", "acme/.", "acme/app?x", "ac me/app", "-acme/app"] {
            #expect(GitHubRepository(slug) == nil, "\(slug)")
        }
    }

    @Test("what a link opens is only an http or https URL with a host and no user name")
    func openable() {
        for text in ["https://example.com", "http://example.com/a?b=c#d"] { #expect(LinkTarget.isOpenable(URL(string: text)!), "\(text)") }
        for text in ["javascript:alert(1)", "mailto:a@example.com", "tel:123", "file:///x", "myapp://x", "https://a@example.com", "https:///x", "data:text/html,x"] {
            #expect(!LinkTarget.isOpenable(URL(string: text)!), "\(text)")
        }
    }

    @Test("text with no link comes back as it was, and an empty string is empty")
    func noLinks() {
        #expect(runs(LinkedText.attributed("nothing to open here", repository: nil)).count == 1)
        #expect(LinkedText.attributed("", repository: nil).characters.isEmpty)
    }
}
