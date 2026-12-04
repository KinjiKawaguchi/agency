import Foundation

/// What a link in authored text may open, in one place: an `http` or `https` URL whose authority, as it was written, is a host of letters, digits, dots and hyphens and an
/// optional port, and nothing else. No user name or password (`https://a.test@b.test/` reads as `a.test` and opens `b.test`), no escape (`https://a.test%2Eb.test/` reads as
/// `a.test` and opens `a.test.b.test`), no bracket and no backslash: the host the reader sees is the host the system opens. Anything else is not a link: it stays words,
/// which the reader sees as they were written.
public enum LinkTarget {
    public static func isOpenable(_ url: URL) -> Bool {
        guard let scheme = url.scheme?.lowercased(), scheme == "http" || scheme == "https" else { return false }
        guard let host = url.host(percentEncoded: false), isPlainAuthority(authority(of: url.absoluteString), host: host) else { return false }
        return url.user == nil && url.password == nil
    }

    /// Whether what was written between `://` and the first `/`, `?` or `#` is a host and an optional port in plain characters, and the URL's own host is that host.
    private static func isPlainAuthority(_ written: Substring, host: String) -> Bool {
        let parts = written.split(separator: ":", maxSplits: 1, omittingEmptySubsequences: false)
        guard let name = parts.first, name.unicodeScalars.allSatisfy(isHostCharacter), name.lowercased() == host.lowercased(), hasPlainLabels(name) else { return false }
        guard parts.count == 2 else { return true }
        return (1...5).contains(parts[1].count) && parts[1].unicodeScalars.allSatisfy { ("0"..."9").contains($0) }
    }

    /// Labels between the dots are not empty and do not begin or end with a hyphen; one trailing dot (a name written absolute) is allowed.
    private static func hasPlainLabels(_ name: Substring) -> Bool {
        let labels = name.split(separator: ".", omittingEmptySubsequences: false)
        let checked = name.hasSuffix(".") ? labels.dropLast() : labels[...]
        return !checked.isEmpty && checked.allSatisfy { !$0.isEmpty && !$0.hasPrefix("-") && !$0.hasSuffix("-") }
    }

    private static func isHostCharacter(_ scalar: Unicode.Scalar) -> Bool {
        scalar.isASCII && (scalar.properties.isAlphabetic || ("0"..."9").contains(scalar) || scalar == "." || scalar == "-")
    }

    /// The URL a written target names, or `nil` when it is not one that may be opened.
    static func url(from written: String) -> URL? {
        let text = written.trimmingCharacters(in: .whitespacesAndNewlines)
        guard text.unicodeScalars.allSatisfy({ $0.isASCII && $0.value > 0x20 && $0.value != 0x7F }), let url = URL(string: text), isOpenable(url) else { return nil }
        return url
    }

    /// The words that tell the reader where a link whose text is not its address really leads: its host after the text, as ` (example.com)`; `nil` when the text is
    /// the address.
    public static func disclosure(label: String, target: URL) -> String? {
        guard label.trimmingCharacters(in: .whitespacesAndNewlines) != target.absoluteString, let host = target.host(percentEncoded: false) else { return nil }
        return " (\(host.lowercased()))"
    }

    /// What stands between `://` and the first `/`, `?` or `#`: where the user name, the host and the port are.
    static func authority(of address: String) -> Substring {
        guard let scheme = address.range(of: "://") else { return "" }
        let rest = address[scheme.upperBound...]
        return rest.prefix { $0 != "/" && $0 != "?" && $0 != "#" }
    }
}
