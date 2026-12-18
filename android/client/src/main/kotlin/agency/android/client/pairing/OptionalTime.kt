package agency.android.client.pairing

import kotlinx.serialization.KSerializer
import kotlinx.serialization.descriptors.PrimitiveKind
import kotlinx.serialization.descriptors.PrimitiveSerialDescriptor
import kotlinx.serialization.encoding.Decoder
import kotlinx.serialization.encoding.Encoder
import kotlinx.serialization.json.JsonDecoder
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonPrimitive

/**
 * A time the node wrote as text, read so that an odd one never takes the answer with it: a string is kept as it is, and anything else (a number, an object, a null) is left out, which the list
 * says by not showing a day for that device. Whether the text is a time is for the one who shows it.
 */
@OptIn(kotlinx.serialization.ExperimentalSerializationApi::class)
internal object OptionalTime : KSerializer<String?> {
    override val descriptor = PrimitiveSerialDescriptor("OptionalTime", PrimitiveKind.STRING)

    override fun deserialize(decoder: Decoder): String? {
        val element = (decoder as? JsonDecoder)?.decodeJsonElement() ?: return decoder.decodeString()
        return (element as? JsonPrimitive)?.takeIf { it.isString && element !is JsonNull }?.content
    }

    override fun serialize(encoder: Encoder, value: String?) {
        if (value == null) encoder.encodeNull() else encoder.encodeString(value)
    }
}
