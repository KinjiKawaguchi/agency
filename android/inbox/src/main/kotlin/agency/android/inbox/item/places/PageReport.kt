package agency.android.inbox.item.places

import agency.android.client.inbox.RequestOption
import agency.android.client.inbox.places.Place
import agency.android.client.inbox.places.placesFrom
import agency.android.client.inbox.places.recommendedOptionOf
import agency.android.inbox.item.explanation.page.PageNews
import agency.android.inbox.item.explanation.page.PageNewsWord

// What the relay told of a request's page once it was drawn (docs/protocol.md, "Places and the page's recommendation"): its places, and the option it recommends. Both are read again here as
// untrusted text, and each is taken once, as the relay says each once: a later one is not the relay's.

/** The places of the drawn page (null until the relay listed them) and the option key it recommends (null until it said one). */
internal data class PageReport(val places: List<Place>? = null, val recommends: String? = null) {
    /** The report after one word of the relay about the page: a list or an option that is not of the relay's shape changes nothing. */
    fun after(news: PageNews): PageReport = when (news.word) {
        PageNewsWord.PLACES -> if (places != null) this else copy(places = placesFrom(news.text))
        PageNewsWord.RECOMMENDS -> if (recommends != null) this else copy(recommends = recommendedOptionOf(news.text))
    }

    /** The option the page recommends, only when its key is one of the request's options: it is shown as the page's, and it picks nothing. */
    fun recommendedAmong(options: List<RequestOption>): RequestOption? = recommends?.let { key -> options.firstOrNull { it.key == key } }

    /** The place of the page that has [id], while the page has it. */
    fun placeOf(id: String): Place? = places?.firstOrNull { it.id == id }
}

/** One post's place as the thread names it: the id its line names, and the heading to show, the page's while the page has the place. */
internal fun PageReport.shownPlace(named: Place): Place = placeOf(named.id) ?: named

/** The comments of one place, in the thread's order, and whether the page as it is now has the place. */
internal data class PlaceComments<T>(val place: Place, val isInPage: Boolean, val comments: List<T>)

/**
 * The posts that are about a place, listed by place: the page's places first, in the page's order, each with the page's heading, then the places the page does not have (or before the
 * page listed its places), in the order the thread first names them, with the heading of that first line. A place no comment is about is not listed.
 */
internal fun <T> PageReport.commentsByPlace(posts: List<T>, placeOfPost: (T) -> Place?): List<PlaceComments<T>> {
    val named = posts.mapNotNull { post -> placeOfPost(post)?.let { it to post } }
    val ids = named.map { it.first.id }.distinct()
    val inPage = places.orEmpty().map(Place::id).filter { it in ids }
    val others = ids.filterNot { it in inPage }
    return (inPage + others).map { id ->
        val about = named.filter { it.first.id == id }
        val page = placeOf(id)
        PlaceComments(page ?: about.first().first, page != null, about.map { it.second })
    }
}
