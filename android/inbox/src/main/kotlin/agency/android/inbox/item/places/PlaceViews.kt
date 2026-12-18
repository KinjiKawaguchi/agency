package agency.android.inbox.item.places

import agency.android.client.inbox.places.Place
import agency.android.client.text.shownLabel
import agency.android.inbox.InboxWords
import agency.android.inbox.inboxTime
import agency.android.inbox.item.FeedPost
import androidx.compose.foundation.layout.*
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp

// The app's own controls and lists for the places of a request's page (docs/glossary.md, "Place", "Page's recommendation"). Nothing here goes into the page: the places come from the relay's
// list, and the comments, their counts and who wrote them stay in the app.

/** The place a comment is about, above its words. */
@Composable
internal fun AboutPlace(place: Place, words: InboxWords) {
    Text(words.text("thread.aboutPlace", "heading" to place.heading), Modifier.testTag("about-place:${place.id}"),
        style = MaterialTheme.typography.labelMedium, color = MaterialTheme.colorScheme.onSurfaceVariant)
}

/** The choice of the place a comment is about: the whole request, or one of the page's places as the relay listed them. A chosen place the page no longer lists stays chosen and is shown. */
@Composable
internal fun PlacePicker(places: List<Place>, chosen: Place?, enabled: Boolean, words: InboxWords, onChoose: (Place?) -> Unit) {
    var isOpen by remember { mutableStateOf(false) }
    val label = words.text("places.label")
    val shown = chosen?.heading?.let(::shownLabel) ?: words.text("places.wholeRequest")
    Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
        Text(label, style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
        Box {
            OutlinedButton({ isOpen = true }, Modifier.fillMaxWidth().testTag("place-picker").semantics { contentDescription = "$label: $shown" }, enabled = enabled) {
                Text(shown, Modifier.fillMaxWidth(), maxLines = 1, overflow = TextOverflow.Ellipsis)
            }
            DropdownMenu(isOpen, { isOpen = false }) {
                PlaceChoice(words.text("places.wholeRequest"), "place:whole") { isOpen = false; onChoose(null) }
                places.forEach { place -> PlaceChoice(shownLabel(place.heading), "place:${place.id}") { isOpen = false; onChoose(place) } }
            }
        }
    }
}

@Composable
private fun PlaceChoice(text: String, tag: String, onClick: () -> Unit) {
    DropdownMenuItem({ Text(text, maxLines = 2, overflow = TextOverflow.Ellipsis) }, onClick, Modifier.testTag(tag))
}

/** What the page recommends, told as the page's and apart from the author's recommendation: it picks nothing, and only the app's own Decide decides. */
@Composable
internal fun PageRecommendsNote(author: String, option: String, words: InboxWords) {
    Text(words.text("places.recommends", "author" to author, "option" to shownLabel(option)), Modifier.testTag("page-recommends"),
        style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
}

/** The comments on the page's places, listed by place: each place's heading (marked when the page as it is now does not have it), then its comments, oldest first. */
@Composable
internal fun PlacesCommentsView(groups: List<PlaceComments<FeedPost>>, words: InboxWords) {
    OutlinedCard(Modifier.fillMaxWidth().testTag("place-comments")) {
        Column(Modifier.padding(16.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
            Text(words.text("places.comments"), Modifier.semantics { heading() }, style = MaterialTheme.typography.titleSmall)
            if (groups.isEmpty()) Text(words.text("places.none"), style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
            groups.forEach { group -> PlaceGroup(group, words) }
        }
    }
}

@Composable
private fun PlaceGroup(group: PlaceComments<FeedPost>, words: InboxWords) {
    Column(Modifier.testTag("place-comments:${group.place.id}"), verticalArrangement = Arrangement.spacedBy(6.dp)) {
        Text(shownLabel(group.place.heading), fontWeight = FontWeight.Medium, style = MaterialTheme.typography.labelLarge)
        if (!group.isInPage) Text(words.text("places.notInPage"), Modifier.testTag("place-not-in-page"),
            style = MaterialTheme.typography.labelSmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
        group.comments.forEach { post ->
            Column(verticalArrangement = Arrangement.spacedBy(2.dp)) {
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    Text(post.author, Modifier.weight(1f), style = MaterialTheme.typography.labelMedium)
                    Text(inboxTime(post.at), style = MaterialTheme.typography.labelSmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
                }
                Text(post.text, style = MaterialTheme.typography.bodyMedium)
            }
        }
    }
}
