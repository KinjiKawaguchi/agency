package agency.android.organization

import agency.android.client.organization.convergence.ConvergenceReads
import agency.android.client.reading.*

import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.*
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.*
import androidx.compose.ui.unit.dp
import kotlin.coroutines.CoroutineContext
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch

/** The host supplies reads and navigation. No tab or destination is invented by this tree pane. */
@Composable
fun OrganizationTreeScreen(read: OrganizationTreeRead, onRetry: (String?) -> Unit,
    onSelect: ((String, String) -> Unit)?, modifier: Modifier = Modifier,
    listState: LazyListState = rememberLazyListState(), marks: Map<String, Set<String>> = emptyMap(),
    convergence: ConvergenceReads? = null, reads: CoroutineContext = Dispatchers.IO) {
    val words = OrganizationWords.forLanguage(LocalConfiguration.current.locales[0].language)
    Surface(modifier.fillMaxSize(), color = MaterialTheme.colorScheme.background) {
        BoxWithConstraints {
            Box(Modifier.width(if (maxWidth >= 720.dp) 360.dp else maxWidth).fillMaxHeight()) {
                when (read) {
                    Reading.Loading -> Column(Modifier.padding(16.dp)) { TreeLoading(words, "org-loading") }
                    is Reading.Unreadable -> Column(Modifier.padding(16.dp)) { TreeFailure(words) { onRetry(null) } }
                    is Reading.Partial -> TreePane(read.readSoFar, words, onRetry, onSelect, listState, marks, convergence, reads)
                    is Reading.Complete -> if (read.value.isEmpty()) {
                        Column(Modifier.padding(16.dp)) { TreeEmpty(words) }
                    } else TreePane(read.value, words, onRetry, onSelect, listState, marks, convergence, reads)
                }
            }
        }
    }
}

@Composable
private fun TreePane(branches: List<OrganizationBranch>, words: OrganizationWords,
    onRetry: (String?) -> Unit, onSelect: ((String, String) -> Unit)?, scroll: LazyListState, marks: Map<String, Set<String>>,
    convergence: ConvergenceReads?, reads: CoroutineContext) {
    var folded by remember { mutableStateOf(emptySet<TreePosition>()) }
    var limits by remember { mutableStateOf(emptyMap<TreePosition, Int>()) }
    val lines = remember(branches, folded, limits, convergence) { treeLines(branches, folded, limits, convergence != null) }
    val density = LocalDensity.current.density
    val scope = rememberCoroutineScope()
    val first by remember(lines, density) { derivedStateOf {
        scroll.layoutInfo.visibleItemsInfo.firstOrNull { item ->
            val stack = lines.getOrNull(item.index)?.ancestors()
            val height = (stack?.shown?.size ?: 0) + if (stack?.hidden?.isNotEmpty() == true) 1 else 0
            item.offset + item.size > height * 44 * density
        }?.index ?: scroll.firstVisibleItemIndex
    } }
    val reading = first?.let { lines.getOrNull(it) }
    Box(Modifier.fillMaxSize()) {
        LazyColumn(state = scroll, modifier = Modifier.fillMaxSize().testTag("org-tree")
            .semantics { contentDescription = words.text("treeLabel") }, contentPadding = PaddingValues(16.dp)) {
            items(lines, key = { it.key }) { line ->
                TreeLineView(line, words, reading?.depth() ?: 0, onRetry, onSelect, marks, convergence, reads,
                    onFold = { key -> folded = if (key in folded) folded - key else folded + key },
                    onMore = { key -> limits = limits + (key to ((limits[key] ?: CHILD_PAGE) + CHILD_PAGE)) })
            }
        }
        reading?.let { line -> TreeAncestors(line, words) { id ->
            val index = lines.indexOfFirst { it is TreeLine.Node && it.org.id == line.org.id && it.unit.id == id }
            if (index >= 0) scope.launch {
                // Leave the target below its own ancestor stack, rather than behind the overlay.
                val stack = lines[index].ancestors()
                val rows = stack.shown.size + if (stack.hidden.isEmpty()) 0 else 1
                scroll.scrollToItem(index, -(rows * 44 * density).toInt())
            }
        } }
    }
}
