package agency.android.client.inbox

import agency.android.client.held.HeldNewKpi
import kotlinx.serialization.KSerializer
import kotlinx.serialization.descriptors.SerialDescriptor
import kotlinx.serialization.encoding.Decoder
import kotlinx.serialization.encoding.Encoder
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonDecoder
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonEncoder
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.longOrNull

// A field a screen words a held change from, beyond the kind and the node's own words: read leniently, so that a node that writes it in another form (or a newer node) does not take the
// change, or the account's whole answer, away. The field is left out and the change is said in the node's own words.

/** A text: left out unless it is a non-empty string. */
internal object LenientText : KSerializer<String?> {
    override val descriptor: SerialDescriptor = JsonElement.serializer().descriptor
    override fun deserialize(decoder: Decoder): String? =
        ((decoder as JsonDecoder).decodeJsonElement() as? JsonPrimitive)?.takeIf { it.isString && it.content.isNotEmpty() }?.content
    override fun serialize(encoder: Encoder, value: String?) { (encoder as JsonEncoder).encodeJsonElement(value?.let(::JsonPrimitive) ?: JsonNull) }
}

/** A list of texts: left out unless it is a non-empty list of non-empty strings. */
internal object LenientTexts : KSerializer<List<String>?> {
    override val descriptor: SerialDescriptor = JsonElement.serializer().descriptor
    override fun deserialize(decoder: Decoder): List<String>? {
        val list = (decoder as JsonDecoder).decodeJsonElement() as? JsonArray ?: return null
        val texts = list.map { (it as? JsonPrimitive)?.takeIf { one -> one.isString && one.content.isNotEmpty() }?.content }
        return if (texts.isEmpty() || texts.any { it == null }) null else texts.filterNotNull()
    }
    override fun serialize(encoder: Encoder, value: List<String>?) {
        (encoder as JsonEncoder).encodeJsonElement(value?.let { JsonArray(it.map(::JsonPrimitive)) } ?: JsonNull)
    }
}

/** A new KPI: left out unless it is an object with a non-empty string `label`; each other part is left out unless it is a non-empty string. */
internal object LenientNewKpi : KSerializer<HeldNewKpi?> {
    override val descriptor: SerialDescriptor = JsonElement.serializer().descriptor
    override fun deserialize(decoder: Decoder): HeldNewKpi? {
        val given = (decoder as JsonDecoder).decodeJsonElement() as? JsonObject ?: return null
        fun text(name: String) = (given[name] as? JsonPrimitive)?.takeIf { it.isString && it.content.isNotEmpty() }?.content
        return text("label")?.let { HeldNewKpi(it, text("unit"), text("currency"), text("goodWhen")) }
    }
    override fun serialize(encoder: Encoder, value: HeldNewKpi?) {
        val parts = value?.let { mapOf("label" to it.label, "unit" to it.unit, "currency" to it.currency, "goodWhen" to it.goodWhen) }
        (encoder as JsonEncoder).encodeJsonElement(parts?.let { all -> JsonObject(all.mapNotNull { (name, one) -> one?.let { name to JsonPrimitive(it) } }.toMap()) } ?: JsonNull)
    }
}

/** A whole number of at least 0, as a budget is: left out unless it is one (not a string, not a fraction). */
internal object LenientCount : KSerializer<Long?> {
    override val descriptor: SerialDescriptor = JsonElement.serializer().descriptor
    override fun deserialize(decoder: Decoder): Long? =
        ((decoder as JsonDecoder).decodeJsonElement() as? JsonPrimitive)?.takeIf { !it.isString }?.longOrNull?.takeIf { it >= 0 }
    override fun serialize(encoder: Encoder, value: Long?) { (encoder as JsonEncoder).encodeJsonElement(value?.let(::JsonPrimitive) ?: JsonNull) }
}
