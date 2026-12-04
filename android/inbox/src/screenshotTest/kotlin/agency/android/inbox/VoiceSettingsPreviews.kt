package agency.android.inbox

import android.content.res.Configuration
import agency.android.talk.TalkWords
import agency.android.talk.voice.*
import androidx.compose.foundation.layout.*
import androidx.compose.material3.Surface
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.tooling.preview.Preview
import androidx.compose.ui.unit.dp
import com.android.tools.screenshot.PreviewTest

@Preview(name = "phone-ja-light", widthDp = 390, locale = "ja", uiMode = Configuration.UI_MODE_NIGHT_NO)
@Preview(name = "phone-ja-dark", widthDp = 390, locale = "ja", uiMode = Configuration.UI_MODE_NIGHT_YES)
@Preview(name = "phone-en-light", widthDp = 390, locale = "en", uiMode = Configuration.UI_MODE_NIGHT_NO)
@Preview(name = "phone-en-dark", widthDp = 390, locale = "en", uiMode = Configuration.UI_MODE_NIGHT_YES)
@Preview(name = "wide-ja-light", widthDp = 900, locale = "ja", uiMode = Configuration.UI_MODE_NIGHT_NO)
@Preview(name = "wide-ja-dark", widthDp = 900, locale = "ja", uiMode = Configuration.UI_MODE_NIGHT_YES)
@Preview(name = "wide-en-light", widthDp = 900, locale = "en", uiMode = Configuration.UI_MODE_NIGHT_NO)
@Preview(name = "wide-en-dark", widthDp = 900, locale = "en", uiMode = Configuration.UI_MODE_NIGHT_YES)
annotation class VoiceSettingsPreviews

@Composable
private fun VoiceSettingsExample(choices: VoiceChoices = VoiceChoices(), where: VoiceAvailability = VoiceAvailability.BOTH,
    service: VoiceService? = VoiceService("example.speech", "Example Speech")) {
    val language = LocalConfiguration.current.locales[0].language
    InboxTheme {
        Surface {
            Box(Modifier.fillMaxWidth(), contentAlignment = androidx.compose.ui.Alignment.TopCenter) {
                VoiceSettingsPane(choices, where, TalkWords.forLanguage(language), language, {}, {}, {}, {},
                    Modifier.widthIn(max = 460.dp).fillMaxWidth(), service = service)
            }
        }
    }
}

@PreviewTest @VoiceSettingsPreviews @Composable
fun VoiceServiceConsent() = VoiceSettingsExample(serviceChoices())

@PreviewTest @Preview(name = "off", widthDp = 390, locale = "ja") @Composable
fun VoiceOff() = VoiceSettingsExample(VoiceChoices(enabled = false))

@PreviewTest @Preview(name = "local", widthDp = 390, locale = "ja") @Composable
fun VoiceLocal() = VoiceSettingsExample(where = VoiceAvailability.LOCAL)

@PreviewTest @Preview(name = "checking", widthDp = 390, locale = "ja") @Composable
fun VoiceChecking() = VoiceSettingsExample(where = VoiceAvailability.CHECKING)

@PreviewTest @Preview(name = "unavailable", widthDp = 390, locale = "ja") @Composable
fun VoiceUnavailable() = VoiceSettingsExample(where = VoiceAvailability.UNAVAILABLE)

@PreviewTest @Preview(name = "agreed", widthDp = 390, locale = "ja") @Composable
fun VoiceAgreed() = VoiceSettingsExample(serviceChoices().agree(VoiceLanguage.JAPANESE, "example.speech"))

private fun serviceChoices() = VoiceChoices(japaneseMode = VoiceMode.SERVICE, englishMode = VoiceMode.SERVICE)

@PreviewTest @VoiceSettingsPreviews @Composable
fun VoiceLocalUnavailable() = VoiceSettingsExample(where = VoiceAvailability.SERVICE)

@PreviewTest @VoiceSettingsPreviews @Composable
fun VoiceServiceUnavailable() = VoiceSettingsExample(serviceChoices(), VoiceAvailability.LOCAL)

@PreviewTest @VoiceSettingsPreviews @Composable
fun VoiceServiceWithoutLabel() = VoiceSettingsExample(serviceChoices(), service = VoiceService("example.speech"))
