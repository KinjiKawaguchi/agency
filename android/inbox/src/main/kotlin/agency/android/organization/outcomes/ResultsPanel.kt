package agency.android.organization.outcomes

import agency.android.client.organization.outcomes.*
import agency.android.client.text.shownLabel
import agency.android.organization.OrganizationWords
import androidx.compose.foundation.layout.*
import androidx.compose.material3.*
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp

internal sealed interface ResultsNumbers {
    data object Loading : ResultsNumbers
    data class Answer(val read: OutcomesRead) : ResultsNumbers
}

@Composable
internal fun ResultsPanel(numbers: ResultsNumbers) {
    val language = LocalConfiguration.current.locales[0].language
    val words = OrganizationWords.forLanguage(language)
    val read = (numbers as? ResultsNumbers.Answer)?.read
    val outcomes = (read as? OutcomesRead.Ready)?.value
    Column(Modifier.fillMaxWidth().testTag("unit-results"), verticalArrangement = Arrangement.spacedBy(14.dp)) {
        Text(words.text("results.title"), fontSize = 16.sp, fontWeight = FontWeight.SemiBold,
            modifier = Modifier.semantics { heading() })
        if (numbers == ResultsNumbers.Loading) {
            LinearProgressIndicator(Modifier.fillMaxWidth())
            Spacer(Modifier.height(160.dp))
        } else if (read is OutcomesRead.Failed) {
            Text(words.text("readFailed"), color = MaterialTheme.colorScheme.onSurfaceVariant)
        } else if (outcomes == null || outcomes.series.isEmpty()) {
            Text(words.text("results.empty.title"), fontWeight = FontWeight.SemiBold)
            Text(words.text("results.empty.text"), color = MaterialTheme.colorScheme.onSurfaceVariant)
        } else {
            Text(words.text("results.scope"), color = MaterialTheme.colorScheme.onSurfaceVariant, fontSize = 12.sp)
            outcomes.series.forEach { ResultsKpi(it, outcomes.until, outcomes.days, language, words) }
        }
    }
}

@Composable
private fun ResultsKpi(series: KpiSeries, until: String, days: Int, language: String, words: OrganizationWords) {
    val latest = series.points.lastOrNull()
    Column(Modifier.fillMaxWidth().padding(bottom = 14.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        HorizontalDivider()
        Text(shownLabel(series.kpi.label), fontSize = 15.sp, fontWeight = FontWeight.SemiBold,
            modifier = Modifier.semantics { heading() })
        if (latest == null) {
            Text(words.text(if (series.before == null) "results.noNumber" else "outcomes.noNumbers"),
                color = MaterialTheme.colorScheme.onSurfaceVariant)
            series.before?.let { Text(words.text("outcomes.lastNumber", "value" to kpiValue(it.value, series.kpi, language),
                "date" to kpiDate(it.date, language, short = true)), color = MaterialTheme.colorScheme.onSurfaceVariant) }
        } else {
            Text(kpiValue(latest.value, series.kpi, language), fontSize = 34.sp, fontWeight = FontWeight.SemiBold)
            Text(words.text("outcomes.lastNumberIn", "date" to kpiDate(latest.date, language, short = true)),
                color = MaterialTheme.colorScheme.onSurfaceVariant, fontSize = 12.sp)
        }
        if (series.points.isNotEmpty()) KpiCourse(series, until, days, language)
    }
}
