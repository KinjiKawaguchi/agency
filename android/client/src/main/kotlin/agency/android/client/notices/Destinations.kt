package agency.android.client.notices

import java.time.Instant

/** What a place the node sends notices to is: a browser's Web Push subscription, or an app's push token. */
enum class DestinationKind { BROWSER, APP }

/**
 * One place the node sends notices to, as the owner sees it: its name (the label it registered with, made printable) and when it registered. Nothing that could identify an endpoint
 * or a token, and no key, is read.
 */
data class Destination(val kind: DestinationKind, val id: String, val label: String, val registeredAt: Instant)

/** The browsers and the apps the node sends notices to, the browsers first, each list in the node's order. A node that sends nowhere of a kind has none of it. */
data class DestinationList(val destinations: List<Destination>)
