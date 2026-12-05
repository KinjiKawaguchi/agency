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

    @Test("a host that is a number in a shorthand the system reads differently is not a link", arguments: [
        "https://0x7f.1/", "https://2130706433/", "https://127.1/", "https://017700000001/", "https://0x7f000001/", "https://0x7f.0.0.1/", "https://1.2.3/", "https://01.2.3.4/",
        "https://256.1.1.1/", "https://1.2.3.4./", "https://1.2.3.4.5/", "https://8/", "https://0x/", "https://1.2.3.0x4/", "https://example.0x1/", "https://example.12/",
    ])
    func numericShorthands(text: String) {
        #expect(links(LinkedText.attributed(text, repository: nil)).isEmpty, "\(text)")
        #expect(links(LinkedText.reading(parsed(("words", text)), repository: nil)).isEmpty, "a Markdown link to \(text)")
        #expect(URL(string: text).map(LinkTarget.isOpenable) != true, "\(text)")
    }

    @Test("an address of this machine, a private network or a link-local one, and localhost, are not links", arguments: [
        "http://127.0.0.1/", "http://127.255.255.254:8080/x", "http://10.0.0.5/x", "http://10.255.255.255/", "http://172.16.0.1/", "http://172.31.255.255/", "http://192.168.1.1/",
        "http://169.254.169.254/", "http://0.0.0.0/", "http://0.1.2.3/", "http://localhost/", "http://LOCALHOST:8080/", "http://a.localhost/", "http://localhost./", "http://x.y.LocalHost/",
    ])
    func reservedHosts(text: String) {
        #expect(links(LinkedText.attributed(text, repository: nil)).isEmpty, "\(text)")
        #expect(links(LinkedText.reading(parsed(("words", text)), repository: nil)).isEmpty, "a Markdown link to \(text)")
        #expect(URL(string: text).map(LinkTarget.isOpenable) != true, "\(text)")
    }

    @Test("the shared address space, the benchmark range, multicast and the reserved top of the space are not links, at both edges of each", arguments: [
        "http://100.64.0.0/", "http://100.100.100.100/", "http://100.127.255.255/", "http://198.18.0.1/", "http://198.19.255.255/", "http://224.0.0.1/", "http://239.255.255.250/",
        "http://240.0.0.1/", "http://255.255.255.255/", "http://250.1.2.3:8080/x",
    ])
    func moreReservedAddresses(text: String) {
        #expect(links(LinkedText.attributed(text, repository: nil)).isEmpty, "\(text)")
        #expect(links(LinkedText.reading(parsed(("words", text)), repository: nil)).isEmpty, "a Markdown link to \(text)")
    }

    @Test("a name of one label, and a name of a network that is not the internet's, are not links", arguments: [
        "http://freccia/", "http://freccia./", "http://FRECCIA:8080/x", "http://printer.local/", "http://a.b.LOCAL/", "http://local/", "http://home.arpa/", "http://router.home.arpa/",
        "http://app.internal/", "http://internal/", "http://nas.lan/", "http://lan/",
    ])
    func privateNames(text: String) {
        #expect(links(LinkedText.attributed(text, repository: nil)).isEmpty, "\(text)")
        #expect(links(LinkedText.reading(parsed(("words", text)), repository: nil)).isEmpty, "a Markdown link to \(text)")
    }

    @Test("the addresses and names next to those, and public names that only contain them, stay links")
    func neighbours() {
        let texts = [
            "http://100.63.255.255/", "http://100.128.0.0/", "http://198.17.255.255/", "http://198.20.0.0/", "http://223.255.255.255/", "https://example.com/", "https://local.example.com/",
            "https://notlocal.test/", "https://lan.example.org/", "https://internal.example.org/", "https://x.myhome.arpa/", "https://a.b/",
        ]
        for text in texts { #expect(links(LinkedText.attributed(text, repository: nil)) == [text], "\(text)") }
    }

    @Test("a public address in dotted decimal, and a name that only looks like localhost, stay links")
    func publicHosts() {
        for text in ["https://8.8.8.8/", "http://172.15.255.255/", "http://172.32.0.1/", "https://192.169.0.1/", "https://169.255.0.1/", "https://1.2.3.4:8080/x", "https://localhost.example.com/", "https://notlocalhost.test/", "https://0.example.com/"] {
            #expect(links(LinkedText.attributed(text, repository: nil)) == [text], "\(text)")
        }
    }

    @Test("a backslash ends the address, and it is not on the list of what may follow a host: no link, and the host after it is never the target")
    func backslash() {
        let attributed = LinkedText.attributed("https://good.test\\@evil.test/x", repository: nil)
        #expect(links(attributed).isEmpty, "a host that something not on the list follows is not linked")
        #expect(links(LinkedText.attributed("https://good.test\\@evil.test/x and https://other.test/y", repository: nil)) == ["https://other.test/y"], "the rest of the text keeps its links")
        #expect(URL(string: "https://good.test\\@evil.test/x").map(LinkTarget.isOpenable) != true)
    }

    @Test("a host with a port, a trailing dot, capitals and digits stays a link, and the escapes of the path and the query stay")
    func ordinaryAuthorities() {
        for text in ["https://example.com:8080/x", "http://Example.COM./x", "https://8.8.8.8/a", "https://a-b.example.com/p%20q?x=%2F#f%23"] {
            #expect(links(LinkedText.attributed(text, repository: nil)) == [text], "\(text)")
        }
    }

    @Test("a URL with a host that is not ASCII is not a link, and a URL ends where ASCII ends")
    func nonAsciiHost() {
        #expect(links(LinkedText.attributed("https://exаmple.com/x", repository: nil)).isEmpty, "a Cyrillic а in the host")
        #expect(links(LinkedText.attributed("https://日本語.jp/", repository: nil)).isEmpty)
    }

    /// A match that is only a scheme and a host is a link only when white space, the end of the text, ASCII punctuation that ends a sentence or a closing bracket follows it.
    /// The tests generate what follows from the Unicode categories, so that no list of characters written here limits what is held; the Cyrillic letters are written as escapes.
    private static let assigned: [Unicode.Scalar] = (0x80...0x10FFFF).compactMap { Unicode.Scalar($0) }.filter { $0.properties.generalCategory != .unassigned }

    private static func isSeparator(_ scalar: Unicode.Scalar) -> Bool {
        [.spaceSeparator, .lineSeparator, .paragraphSeparator].contains(scalar.properties.generalCategory) || scalar.value == 0x85
    }

    @Test("the scalars that follow a host cover the categories that the rule is about")
    func categoriesOfFollowers() {
        let categories: [Unicode.GeneralCategory] = [.otherPunctuation, .dashPunctuation, .nonspacingMark, .spacingMark, .format]
        for category in categories {
            #expect(Self.assigned.contains { $0.properties.generalCategory == category }, "the generated set has \(category)")
        }
    }

    /// Each scalar of the set is tried in one of these parts, which the tests run side by side: the set is about 150,000 scalars, each made into two texts, and one test with all of them is the
    /// longest of the package.
    private static let parts = 8

    private static func scalars(inPart part: Int) -> [Unicode.Scalar] {
        assigned.enumerated().filter { $0.offset % parts == part }.map(\.element)
    }

    @Test("the parts together are every assigned scalar above ASCII, each once")
    func partsAreTheWholeSet() {
        let all = (0..<Self.parts).flatMap { Self.scalars(inPart: $0) }
        #expect(all.count == Self.assigned.count)
        #expect(Set(all.map(\.value)) == Set(Self.assigned.map(\.value)))
        #expect(Self.assigned.count > 100_000, "the set is the assigned scalars of Unicode, not a few")
    }

    @Test("what follows a scheme and a host decides: every assigned scalar above ASCII that is not white space ends the host's link, in every category", arguments: 0..<parts)
    func afterAHostByCategory(part: Int) {
        var wrong: [String] = []
        for scalar in Self.scalars(inPart: part) {
            let follower = String(scalar)
            for text in ["http://a.b" + follower + "d.com", "https://a.b." + follower + "d"] {
                let linked = !links(LinkedText.attributed(text, repository: nil)).isEmpty
                if linked != Self.isSeparator(scalar) { wrong.append("U+" + String(scalar.value, radix: 16, uppercase: true) + " in " + text.debugDescription) }
            }
        }
        #expect(wrong.isEmpty, Comment(rawValue: wrong.prefix(8).joined(separator: ", ") + " (\(wrong.count))"))
    }

    @Test("a mark that combines with the last character of the host does not make a link of the host")
    func combiningMarkAfterAHost() {
        for mark in ["\u{0301}", "\u{200D}", "\u{FE0F}", "\u{E0100}"] {
            #expect(links(LinkedText.attributed("https://a.b" + mark, repository: nil)).isEmpty, "\(mark.unicodeScalars.map(\.value))")
            #expect(links(LinkedText.attributed("see http://a.b." + mark + " now", repository: nil)).isEmpty, "\(mark.unicodeScalars.map(\.value))")
        }
    }

    @Test("a character on the list that carries a combining mark is not on the list, and a line break of two characters is")
    func listedCharacterWithAMark() {
        for follower in [" \u{0323}", "\"\u{0323}", ">\u{0301}"] {
            #expect(links(LinkedText.attributed("see https://a.b" + follower + "x", repository: nil)).isEmpty, "\(follower.unicodeScalars.map(\.value))")
        }
        #expect(links(LinkedText.attributed("see https://a.b\r\nnext", repository: nil)) == ["https://a.b"])
        #expect(links(LinkedText.attributed("see https://a.b \u{0323}", repository: nil)).isEmpty)
    }

    @Test("the allow-list after a host is white space, the end of the text, ASCII sentence punctuation and closing brackets, and no other ASCII character")
    func asciiAfterAHost() {
        let allowed = Set(" \t\n\r\u{0B}\u{0C}.,;:!?'\")]}>".unicodeScalars)
        for value in UInt8(0)...127 {
            let scalar = Unicode.Scalar(value)
            #expect(LinkScanner.mayFollowAHost(scalar) == allowed.contains(scalar), "U+\(String(value, radix: 16))")
        }
        for follower in ["\"", ">", "}", " ", "\n"] {
            #expect(links(LinkedText.attributed("see https://a.b" + follower + "x", repository: nil)) == ["https://a.b"], "\(follower.debugDescription)")
        }
        for follower in ["<", "{", "|", "\\", "^", "`"] {
            #expect(links(LinkedText.attributed("see https://a.b" + follower + "x", repository: nil)).isEmpty, "\(follower.debugDescription)")
        }
    }

    @Test("a host followed by the end of a sentence, a space or the end of the text is still a link, for http and https")
    func hostOnlyBeforeAnEnd() {
        #expect(links(LinkedText.attributed("see http://a.b.", repository: nil)) == ["http://a.b"])
        #expect(links(LinkedText.attributed("see https://a.b. Next", repository: nil)) == ["https://a.b"])
        #expect(links(LinkedText.attributed("see http://a.b, then", repository: nil)) == ["http://a.b"])
        #expect(links(LinkedText.attributed("http://a.b", repository: nil)) == ["http://a.b"])
        #expect(links(LinkedText.attributed("(http://a.b)", repository: nil)) == ["http://a.b"])
        #expect(links(LinkedText.attributed("https://a.b\u{3000}next", repository: nil)) == ["https://a.b"])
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

    @Test("the scanner's pattern compiles, so that the text is never left as one piece for want of it")
    func patternCompiles() {
        #expect(LinkScanner.expression != nil)
        #expect(LinkScanner.pieces(in: "see https://example.com/a and #12", repository: nil).count > 1)
        #expect(LinkScanner.pieces(in: "", repository: nil).isEmpty)
    }
}
