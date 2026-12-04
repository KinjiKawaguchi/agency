import Foundation

/// What a link in authored text may open, in one place: an `http` or `https` URL whose authority, as it was written, is a host of letters, digits, dots and hyphens and an
/// optional port, and nothing else. No user name or password (`https://a.test@b.test/` reads as `a.test` and opens `b.test`), no escape (`https://a.test%2Eb.test/` reads as
/// `a.test` and opens `a.test.b.test`), no bracket and no backslash: the host the reader sees is the host the system opens. A host whose last label is a number is a link only
/// as four decimal parts (`8.8.8.8`): the system reads the other forms of a number as an address that is not the one that is written. And a link never leads to this machine, a
/// private, link-local, shared or reserved network, or `localhost`, and never to a name of one label or of a network that is not the internet's (`.local`, `.home.arpa`,
/// `.internal`, `.lan`): a tap must not send the reader's browser to their own node or their own network. A public name that resolves to a private address cannot be told
/// from here, and is not caught. Anything else is not a link: it stays words, which the reader sees as they were written.
public enum LinkTarget {
    public static func isOpenable(_ url: URL) -> Bool {
        guard let scheme = url.scheme?.lowercased(), scheme == "http" || scheme == "https" else { return false }
        guard let host = url.host(percentEncoded: false), isPlainAuthority(authority(of: url.absoluteString), host: host) else { return false }
        return url.user == nil && url.password == nil
    }

    /// Whether what was written between `://` and the first `/`, `?` or `#` is a host and an optional port in plain characters, and the URL's own host is that host.
    private static func isPlainAuthority(_ written: Substring, host: String) -> Bool {
        let parts = written.split(separator: ":", maxSplits: 1, omittingEmptySubsequences: false)
        guard let name = parts.first, name.unicodeScalars.allSatisfy(isHostCharacter), name.lowercased() == host.lowercased(), hasPlainLabels(name), isPublicHost(name.lowercased()) else { return false }
        guard parts.count == 2 else { return true }
        return (1...5).contains(parts[1].count) && parts[1].unicodeScalars.allSatisfy { ("0"..."9").contains($0) }
    }

    /// Names that are not the internet's: they lead to the reader's own network or machine, or to nothing.
    private static let privateNameSuffixes = ["localhost", "local", "home.arpa", "internal", "lan"]

    /// Whether the host is a name or an address of the internet: not `localhost`, not a name of one label, not a name under `.local`, `.home.arpa`, `.internal` or `.lan`, and
    /// not an address of `0/8`, `10/8`, `100.64/10`, `127/8`, `169.254/16`, `172.16/12`, `192.168/16`, `198.18/15`, `224/4` or `240/4`. A host whose last label is a number must
    /// be four decimal parts, with no leading zero, each up to 255.
    private static func isPublicHost(_ lowercased: String) -> Bool {
        let bare = lowercased.hasSuffix(".") ? String(lowercased.dropLast()) : lowercased
        if !bare.contains(".") || privateNameSuffixes.contains(where: { bare == $0 || bare.hasSuffix("." + $0) }) { return false }
        let labels = bare.split(separator: ".", omittingEmptySubsequences: false)
        guard let last = labels.last, isNumber(last) else { return true }
        guard !lowercased.hasSuffix("."), let octets = decimalOctets(labels) else { return false }
        return !isReserved(octets)
    }

    /// A label the system may read as a number: decimal digits, or `0x` and hexadecimal digits.
    private static func isNumber(_ label: Substring) -> Bool {
        if label.hasPrefix("0x") { return label.dropFirst(2).unicodeScalars.allSatisfy { ("0"..."9").contains($0) || ("a"..."f").contains($0) } }
        return !label.isEmpty && label.unicodeScalars.allSatisfy { ("0"..."9").contains($0) }
    }

    private static func decimalOctets(_ labels: [Substring]) -> [Int]? {
        guard labels.count == 4 else { return nil }
        let octets = labels.compactMap { label -> Int? in
            guard (1...3).contains(label.count), label == "0" || !label.hasPrefix("0"), label.unicodeScalars.allSatisfy({ ("0"..."9").contains($0) }) else { return nil }
            return Int(label)
        }
        return octets.count == 4 && octets.allSatisfy { $0 <= 255 } ? octets : nil
    }

    private static func isReserved(_ octets: [Int]) -> Bool {
        switch (octets[0], octets[1]) {
        case (0, _), (10, _), (127, _), (169, 254), (192, 168), (224..., _): true
        case (172, 16...31), (100, 64...127), (198, 18...19): true
        default: false
        }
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
