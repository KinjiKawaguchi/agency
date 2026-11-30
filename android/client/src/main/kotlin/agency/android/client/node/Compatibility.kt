package agency.android.client.node

import kotlinx.serialization.Serializable

@Serializable
data class About(
    val contracts: Contracts,
    val capabilities: List<String>,
    val oldestApp: Map<String, String>? = null,
) {
    fun check(app: AppRelease) {
        val api = contracts.clientApi
        requireNode(api.oldest >= 0 && api.current >= api.oldest)
        requireNode(api.current >= 1, Failure.UPDATE_NODE)
        requireNode(api.oldest <= 1, Failure.UPDATE_APP)
        oldestApp?.get("android")?.let { floor ->
            requireNode(compareVersions(app.version, floor) >= 0, Failure.UPDATE_APP)
        }
    }
}

@Serializable data class Contracts(val clientApi: ClientApiRange)
@Serializable data class ClientApiRange(val current: Int, val oldest: Int)

data class AppRelease(val version: String, val build: String) {
    init {
        requireNode(version.matches(Regex("[0-9]{1,6}\\.[0-9]{1,6}\\.[0-9]{1,6}")), Failure.INVALID_INPUT)
        requireNode(build.matches(Regex("[0-9]+")) && build.toULongOrNull() != null, Failure.INVALID_INPUT)
        requireNode(header.length <= 64, Failure.INVALID_INPUT)
    }
    val header: String get() = "android/$version ($build)"
}

private fun compareVersions(left: String, right: String): Int {
    requireNode(right.matches(Regex("[0-9]{1,6}\\.[0-9]{1,6}\\.[0-9]{1,6}")))
    return left.split('.').map(String::toInt).zip(right.split('.').map(String::toInt))
        .map { (a, b) -> a.compareTo(b) }.firstOrNull { it != 0 } ?: 0
}
