package agency.android.inbox.item.explanation.page

/** What the installed web view offers the host: each of these is a feature the host cannot draw a page without. */
internal data class HostFeatures(
    val hasDocumentStartScript: Boolean,
    val hasProxyOverride: Boolean,
    val hasWebMessageListener: Boolean,
    /** The renderer runs in a process of its own: what keeps a page off the app's files and stores, since the host shares the app's user id. */
    val hasRendererProcess: Boolean,
)

/** Why a page is not drawn with its scripts: the words of the fallback say so. */
internal enum class PageUnavailable {
    NO_DOCUMENT_START_SCRIPT,
    NO_PROXY_OVERRIDE,
    NO_WEB_MESSAGE_LISTENER,
    NO_RENDERER_PROCESS,
    PROXY_NOT_APPLIED,
    RELAY_NOT_READY,
    TOO_LARGE,
    BAD_REQUEST,
    NO_SURFACE,
    NO_OWN_STORAGE,
}

internal sealed interface PageGate {
    data object Open : PageGate
    data class Closed(val reason: PageUnavailable) : PageGate
}

/**
 * A page is drawn with its scripts only when the web view has every feature the rules rest on, the proxy override was applied, and the relay said it is ready. The first missing one
 * closes the gate: nothing is drawn in its place, the page's fallback is.
 */
internal fun gateOf(features: HostFeatures, isProxyApplied: Boolean, isRelayReady: Boolean): PageGate = when {
    !features.hasDocumentStartScript -> PageGate.Closed(PageUnavailable.NO_DOCUMENT_START_SCRIPT)
    !features.hasProxyOverride -> PageGate.Closed(PageUnavailable.NO_PROXY_OVERRIDE)
    !features.hasWebMessageListener -> PageGate.Closed(PageUnavailable.NO_WEB_MESSAGE_LISTENER)
    !features.hasRendererProcess -> PageGate.Closed(PageUnavailable.NO_RENDERER_PROCESS)
    !isProxyApplied -> PageGate.Closed(PageUnavailable.PROXY_NOT_APPLIED)
    !isRelayReady -> PageGate.Closed(PageUnavailable.RELAY_NOT_READY)
    else -> PageGate.Open
}
