import AgencyProtocol
import Foundation

/// A place of a request's page (docs/glossary.md, "Place"): the id of its element and the words of its heading.
public struct PagePlace: Codable, Hashable, Sendable {
    public let id: String
    public let heading: String

    public init(id: String, heading: String) {
        self.id = id
        self.heading = heading
    }
}

/// The places of a request's page and what the page recommends (docs/protocol.md, "Places and the page's recommendation"), and a comment about a place, which carries the place in its own words
/// ("Comments"): its first line is `[place #<id>: <heading>]`, and the comment follows on the next line. The line is part of the text the owner's device signs; nothing else of the place travels.
/// Everything the relay says comes from the author's page, so it is read as untrusted text.
public enum PagePlaces {
    /// The most places one page has, and the longest heading and option key the relay says.
    public static let mostPlaces = 50
    public static let mostHeading = 200
    public static let mostOption = 200

    private static let linePrefix = "[place #"

    /// Whether `id` is of the place form, `[A-Za-z0-9][A-Za-z0-9_-]{0,99}`: the relay lists no other, and a comment's line names no other.
    public static func isPlaceID(_ id: String) -> Bool {
        let scalars = Array(id.unicodeScalars)
        guard let first = scalars.first, scalars.count <= 100, isAlphanumeric(first) else { return false }
        return scalars.dropFirst().allSatisfy { isAlphanumeric($0) || $0 == "_" || $0 == "-" }
    }

    private static func isAlphanumeric(_ scalar: Unicode.Scalar) -> Bool {
        ("a"..."z").contains(scalar) || ("A"..."Z").contains(scalar) || ("0"..."9").contains(scalar)
    }

    /// The line that names a place: its heading on one line, as it was shown.
    public static func line(_ place: PagePlace) -> String {
        "\(linePrefix)\(place.id): \(NodeLabel.shown(oneLine(place.heading)))]"
    }

    /// The text with each run of white space as one space, trimmed.
    private static func oneLine(_ text: String) -> String {
        var scalars = String.UnicodeScalarView()
        var isInSpace = false
        for scalar in text.unicodeScalars {
            if scalar.properties.isWhitespace {
                if !isInSpace { scalars.append(" ") }
                isInSpace = true
            } else {
                scalars.append(scalar)
                isInSpace = false
            }
        }
        return String(scalars).trimmingCharacters(in: .whitespaces)
    }

    /// What is sent and signed for `text` about `place`: no words are no words (a place alone says nothing), and words about a place carry its line first. Both are trimmed as every sent text is.
    public static func sentText(_ text: String, place: PagePlace?) -> String {
        let words = text.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !words.isEmpty, let place else { return words }
        return "\(line(place))\n\(words)"
    }

    /// A message of a thread read for its place: the place its first line names, and the rest. A text with no such line, or a line whose id is not of the place form or whose heading is
    /// empty, is the text as it is. The text is read by its scalars, so that a carriage return before the line feed is part of the line, as it is for the other clients.
    public static func placed(_ text: String) -> (place: PagePlace?, body: String) {
        let scalars = Array(text.unicodeScalars)
        let prefix = Array(linePrefix.unicodeScalars)
        guard scalars.starts(with: prefix), let end = scalars.firstIndex(of: "\n"), end > prefix.count, scalars[end - 1] == "]" else { return (nil, text) }
        let inside = scalars[prefix.count..<(end - 1)]
        guard let colon = inside.firstIndex(of: ":"), colon + 1 < inside.endIndex, inside[colon + 1] == " " else { return (nil, text) }
        let id = String(String.UnicodeScalarView(inside[inside.startIndex..<colon]))
        let heading = String(String.UnicodeScalarView(inside[(colon + 2)...])).trimmingCharacters(in: .whitespaces)
        guard !heading.isEmpty, isPlaceID(id) else { return (nil, text) }
        return (PagePlace(id: id, heading: heading), String(String.UnicodeScalarView(scalars[(end + 1)...])))
    }

    /// The places in the relay's list, or none when the list is not one the relay makes (too many, an entry of another shape, an id twice): a list that is wrong in part is not trusted in part.
    public static func places(from json: String) -> [PagePlace]? {
        guard let data = json.data(using: .utf8), let value = try? JSONSerialization.jsonObject(with: data, options: [.fragmentsAllowed]), let list = value as? [Any], list.count <= mostPlaces
        else { return nil }
        let places = list.compactMap(place(of:))
        guard places.count == list.count, Set(places.map(\.id)).count == places.count else { return nil }
        return places
    }

    private static func place(of value: Any) -> PagePlace? {
        guard let entry = value as? [String: Any], entry.count == 2, let id = entry["id"] as? String, let heading = entry["heading"] as? String, isPlaceID(id) else { return nil }
        let words = NodeLabel.shown(heading).trimmingCharacters(in: .whitespacesAndNewlines)
        guard !words.isEmpty, words.unicodeScalars.count <= mostHeading else { return nil }
        return PagePlace(id: id, heading: words)
    }

    /// The option a page says it recommends, or none for a text the relay never says: empty, too long, or with a hidden character. Whether it is an option of the request is the screen's check.
    public static func recommendedOption(_ text: String) -> String? {
        guard !text.isEmpty, text.unicodeScalars.count <= mostOption, !NodeLabel.hasHidden(text) else { return nil }
        return text
    }
}
