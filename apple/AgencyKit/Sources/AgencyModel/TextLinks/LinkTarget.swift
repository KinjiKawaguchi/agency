import Foundation

/// What a link in authored text may open, in one place: an `http` or `https` URL with a host written in ASCII and no user name or password (`https://a.test@b.test/`
/// reads as `a.test` and opens `b.test`). Anything else is not a link: it stays words, which the reader sees as they were written.
public enum LinkTarget {
    public static func isOpenable(_ url: URL) -> Bool {
        guard let scheme = url.scheme?.lowercased(), scheme == "http" || scheme == "https" else { return false }
        guard let host = url.host(percentEncoded: false), !host.isEmpty, host.unicodeScalars.allSatisfy(\.isASCII) else { return false }
        return url.user == nil && url.password == nil && !authority(of: url.absoluteString).contains("@")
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
