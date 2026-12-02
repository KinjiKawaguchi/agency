package agency.android.client.signin

import agency.android.client.node.AppRelease
import agency.android.client.node.NodeAddress
import agency.android.client.node.NodeTransport
import agency.android.client.node.wireJson
import java.net.URI
import kotlinx.serialization.json.*

/** Raw components prevent encoded separators or duplicate fields from acquiring another meaning. */
internal fun callbackCode(callback: String, address: NodeAddress, state: String): String {
    checkSignIn(callback.length <= 4096, SignInProblem.INVALID_CALLBACK)
    val uri = try { URI(callback) } catch (_: Exception) {
        throw SignInFailure(SignInProblem.INVALID_CALLBACK)
    }
    val origin = URI(address.origin)
    checkSignIn(uri.scheme.equals("https", ignoreCase = true) &&
        uri.host.equals(origin.host, ignoreCase = true) &&
        (if (uri.port == -1) 443 else uri.port) == (if (origin.port == -1) 443 else origin.port) &&
        uri.rawUserInfo == null && uri.rawPath == "/app/callback" && uri.rawQuery == null,
        SignInProblem.INVALID_CALLBACK)
    val fields = uri.rawFragment?.split('&')?.map { it.split('=', limit = 2) }
    checkSignIn(fields != null && fields.size == 2 && fields.all { it.size == 2 } &&
        fields.map { it[0] }.toSet() == setOf("code", "state"), SignInProblem.INVALID_CALLBACK)
    val values = fields!!.associate { it[0] to it[1] }
    checkSignIn(values["state"] == state, SignInProblem.INVALID_CALLBACK)
    val code = values.getValue("code")
    checkSignIn(code.matches(Regex("[A-Za-z0-9_-]{43}")), SignInProblem.INVALID_CALLBACK)
    return code
}

internal fun redeem(transport: NodeTransport, code: String, verifier: String, release: AppRelease): String {
    val body = buildJsonObject { put("code", code); put("verifier", verifier) }.toString()
    val response = transport.exchange("/app/redeem",
        mapOf("x-agency-client" to release.header, "x-agency-client-api" to "1"), body)
    checkSignIn(response.status == 200, SignInProblem.REJECTED)
    val value = try {
        (wireJson.parseToJsonElement(response.body) as? JsonObject)?.get("token") as? JsonPrimitive
    } catch (_: Exception) { null }
    // This validates a header value, not a JWT identity. The node verifies identity on subsequent reads.
    checkSignIn(value?.isString == true && value.content.length in 1..16384 &&
        value.content.all { it in '!'..'~' }, SignInProblem.INVALID_RESPONSE)
    return value!!.content
}
