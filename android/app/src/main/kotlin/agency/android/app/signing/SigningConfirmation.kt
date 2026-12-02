package agency.android.app.signing

import agency.android.client.text.shownLabel
import agency.android.client.text.shownText
import agency.android.client.text.trimNodeWhitespace

/** Display copies frozen alongside the response; labels are not fields of the signed envelope. */
internal data class SigningConfirmation(val title: String, val choice: String?, val comment: String = "")

internal fun DecisionToSign.confirmation(): SigningConfirmation {
    require(item.key == response.key && item.request.id == response.key.request)
    require(item.request.answerWith == response.answerWith)
    val choice = response.choice?.let { selected ->
        requireNotNull(item.request.options.singleOrNull { it.key == selected }).text
    }
    return SigningConfirmation(shownLabel(item.request.title), choice?.let(::shownLabel),
        shownText(trimNodeWhitespace(response.text)))
}
