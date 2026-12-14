import AgencyAPI
import Foundation

/// One of the relay's words about a page once it is drawn, with what it is about, as the relay said it: its places, as JSON, or the option it recommends. The pick's words are not among them:
/// the apps ask for no pick.
public enum PageNews: Equatable, Sendable {
    case places(String)
    case recommends(String)

    /// The words, each followed by what it is about.
    public static let placesWord = "agency-page-places "
    public static let recommendsWord = "agency-page-recommends "
    /// The longest message of one of these words that is read, the word itself included: fifty places with their longest ids and headings, each character escaped, fit.
    public static let mostCharacters = 80_000

    /// The word a message of the relay is, or `nil` for anything that does not start with one of the two, or is longer than `mostCharacters`.
    public init?(message: String) {
        guard message.utf16.count <= Self.mostCharacters else { return nil }
        if let places = Self.after(Self.placesWord, in: message) {
            self = .places(places)
        } else if let option = Self.after(Self.recommendsWord, in: message) {
            self = .recommends(option)
        } else {
            return nil
        }
    }

    /// The word this is.
    public var word: String {
        switch self {
        case .places: Self.placesWord
        case .recommends: Self.recommendsWord
        }
    }

    /// What follows `word` in `message`, read by scalars, so that a mark after the word's space is part of what follows and not of the word.
    private static func after(_ word: String, in message: String) -> String? {
        let scalars = message.unicodeScalars
        guard scalars.starts(with: word.unicodeScalars) else { return nil }
        return String(String.UnicodeScalarView(scalars.dropFirst(word.unicodeScalars.count)))
    }
}

/// What the relay told of a request's page once it was drawn (docs/protocol.md, "Places and the page's recommendation"): its places, and the option it recommends. Both are read again here as
/// untrusted text, and each is taken once, as the relay says each once: a later one is not the relay's.
public struct PageReport: Equatable, Sendable {
    /// The places of the drawn page; `nil` until the relay listed them.
    public let places: [PagePlace]?
    /// The option key the page recommends; `nil` until it said one.
    public let recommends: String?

    public init(places: [PagePlace]? = nil, recommends: String? = nil) {
        self.places = places
        self.recommends = recommends
    }

    /// The report after one word of the relay about the page: a list or an option that is not of the relay's shape changes nothing.
    public func after(_ news: PageNews) -> PageReport {
        switch news {
        case .places(let json):
            return places == nil ? PageReport(places: PagePlaces.places(from: json), recommends: recommends) : self
        case .recommends(let option):
            return recommends == nil ? PageReport(places: places, recommends: PagePlaces.recommendedOption(option)) : self
        }
    }

    /// The option the page recommends, only when its key is one of the request's options: it is shown as the page's, and it picks nothing.
    public func recommended(among options: [RequestOption]) -> RequestOption? {
        recommends.flatMap { key in options.first { $0.key == key } }
    }

    /// The place of the page that has `id`, while the page has it.
    public func place(id: String) -> PagePlace? {
        places?.first { $0.id == id }
    }

    /// A post's place as the thread names it, with the heading to show: the page's while the page has the place.
    public func shown(_ named: PagePlace) -> PagePlace {
        place(id: named.id) ?? named
    }

    /// The posts that are about a place, listed by place: the page's places first, in the page's order, each with the page's heading, then the places the page does not have (or all of them
    /// before the page listed its places), in the order the posts first name them, with the heading of that first line. A place no post is about is not listed.
    public func commentsByPlace(_ posts: [Post]) -> [PlaceComments] {
        let named = posts.compactMap { post in post.place.map { ($0, post) } }
        var ids: [String] = []
        for (place, _) in named where !ids.contains(place.id) { ids.append(place.id) }
        let inPage = (places ?? []).map(\.id).filter { ids.contains($0) }
        let others = ids.filter { !inPage.contains($0) }
        return (inPage + others).compactMap { id in
            let about = named.filter { $0.0.id == id }
            guard let first = about.first else { return nil }
            let page = place(id: id)
            return PlaceComments(place: page ?? first.0, isInPage: page != nil, comments: about.map(\.1))
        }
    }
}

/// The comments of one place, in the posts' order, and whether the page as it is now has the place.
public struct PlaceComments: Equatable, Sendable, Identifiable {
    public let place: PagePlace
    public let isInPage: Bool
    public let comments: [Post]
    public var id: String { place.id }
}
