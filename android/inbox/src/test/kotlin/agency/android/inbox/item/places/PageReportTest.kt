package agency.android.inbox.item.places

import agency.android.client.inbox.RequestOption
import agency.android.client.inbox.places.Place
import agency.android.inbox.item.explanation.page.PageNews
import agency.android.inbox.item.explanation.page.PageNewsWord
import org.junit.Assert.*
import org.junit.Test

/** What the relay told of a drawn page, as the screen keeps it: each word taken once, and only of the relay's shape. */
class PageReportTest {
    private val list = """[{"id":"costs","heading":"What it costs"},{"id":"plan","heading":"The plan"}]"""
    private val options = listOf(RequestOption("go", "Release", true), RequestOption("wait", "Wait", false))

    @Test fun theFirstListAndTheFirstRecommendationAreKeptAndLaterOnesChangeNothing() {
        val report = PageReport()
            .after(PageNews(PageNewsWord.PLACES, list))
            .after(PageNews(PageNewsWord.PLACES, """[{"id":"other","heading":"Other"}]"""))
            .after(PageNews(PageNewsWord.RECOMMENDS, "wait"))
            .after(PageNews(PageNewsWord.RECOMMENDS, "go"))
        assertEquals(listOf("costs", "plan"), report.places?.map(Place::id))
        assertEquals("wait", report.recommends)
    }

    @Test fun aListOrAnOptionNotOfTheRelaysShapeIsNotTaken() {
        val report = PageReport().after(PageNews(PageNewsWord.PLACES, "[{}]")).after(PageNews(PageNewsWord.RECOMMENDS, "w‮ait"))
        assertNull(report.places)
        assertNull(report.recommends)
    }

    @Test fun theRecommendationIsShownOnlyForAKeyOfTheOptions() {
        assertEquals("wait", PageReport(recommends = "wait").recommendedAmong(options)?.key)
        assertNull(PageReport(recommends = "Wait").recommendedAmong(options))
        assertNull(PageReport().recommendedAmong(options))
    }

    @Test fun commentsAreListedByPlaceInThePagesOrderThenThePlacesItNoLongerHas() {
        val report = PageReport(places = listOf(Place("costs", "What it costs"), Place("plan", "The plan"), Place("risk", "Risks")))
        val posts = listOf(
            "a" to Place("gone", "Old"), "b" to Place("plan", "Plan as it was"), "c" to null, "d" to Place("costs", "Costs"), "e" to Place("plan", "Plan"),
        )
        val groups = report.commentsByPlace(posts) { it.second }
        assertEquals(listOf("costs", "plan", "gone"), groups.map { it.place.id })
        assertEquals(listOf("What it costs", "The plan", "Old"), groups.map { it.place.heading })
        assertEquals(listOf(true, true, false), groups.map { it.isInPage })
        assertEquals(listOf(listOf("d"), listOf("b", "e"), listOf("a")), groups.map { group -> group.comments.map { it.first } })
    }

    @Test fun beforeThePageListsItsPlacesEveryPlaceIsInTheThreadsOrderWithItsLinesHeading() {
        val groups = PageReport().commentsByPlace(listOf(Place("b", "B"), Place("a", "A"), Place("b", "B2"))) { it }
        assertEquals(listOf("b", "a"), groups.map { it.place.id })
        assertEquals("B", groups.first().place.heading)
        assertTrue(groups.none { it.isInPage })
    }

    @Test fun aPostsHeadingIsThePagesWhileThePageHasThePlace() {
        val report = PageReport(places = listOf(Place("costs", "What it costs")))
        assertEquals("What it costs", report.shownPlace(Place("costs", "Costs, as it was")).heading)
        assertEquals("Old", report.shownPlace(Place("gone", "Old")).heading)
    }
}
