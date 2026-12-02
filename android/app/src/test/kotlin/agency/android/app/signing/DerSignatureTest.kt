package agency.android.app.signing

import java.math.BigInteger
import java.util.Base64
import uniffi.agency_client_protocol.prepareEnvelope
import org.junit.Assert.*
import org.junit.Test

class DerSignatureTest {
    private val order = BigInteger("ffffffff00000000ffffffffffffffffbce6faada7179e84f3b9cac2fc632551", 16)

    @Test fun shortRIsLeftPaddedAndA33BytePositiveIntegerLosesOnlyItsSignPad() {
        val short = byteArrayOf(0x12, 0x34)
        val wide = byteArrayOf(0, 0x80.toByte()) + ByteArray(31) { 0x56 }
        val raw = derToRaw(sequence(integer(short), integer(wide)))
        assertEquals(64, raw.size)
        assertArrayEquals(ByteArray(30) + short + order.subtract(BigInteger(1, wide)).toByteArray(), raw)
        assertArrayEquals(wide.drop(1).toByteArray() + ByteArray(30) + short,
            derToRaw(sequence(integer(wide), integer(short))))
    }

    @Test fun highSBecomesLowAndTheHalfOrderBoundaryStays() {
        val half = order.shiftRight(1)
        for ((s, expected) in listOf(BigInteger.ONE to BigInteger.ONE, half to half,
            half.add(BigInteger.ONE) to half, order.subtract(BigInteger.ONE) to BigInteger.ONE)) {
            val raw = derToRaw(sequence(integer(byteArrayOf(1)), integer(s.toByteArray())))
            assertEquals(64, raw.size)
            assertEquals(expected, BigInteger(1, raw.copyOfRange(32, 64)))
        }
    }

    @Test fun orderMinusOneBecomesOneAndCompletesThroughRust() {
        // Public verification fixture with r = G.x and s = n - 1 for this exact signed text.
        val r = BigInteger("6b17d1f2e12c4247f8bce6e563a440f277037d812deb33a0f4a13945d898c296", 16)
        val raw = derToRaw(sequence(integer(r.toByteArray()), integer(order.subtract(BigInteger.ONE).toByteArray())))
        assertArrayEquals(r.toByteArray() + ByteArray(31) + byteArrayOf(1), raw)
        val body = """{"account":"alice","at":"2026-12-02T00:00:00Z","id":"abababababababababababababababab","kind":"answer","org":"acme","payload":{"choice":"yes","text":"Yes"},"target":"r-20260101-000000-abcd","team":"app"}"""
        val key = "p256:BDWIX2Nz7bxE+EelUL9wS65tiGu+sxhGrTMFV0W6g4QCWjuBFUCYTIjc+dV0Wh9sfeJwkZvRDgvG8kQnDmHA/TU="
        prepareEnvelope(body, "approved-android", key).use { prepared ->
            val signature = Base64.getEncoder().encodeToString(raw)
            assertTrue(prepared.completed(signature).contains(signature))
        }
    }

    @Test fun invalidScalarEncodingsAreRefusedInBothPositions() {
        val invalid = listOf(
            byteArrayOf(), byteArrayOf(0), byteArrayOf(0x80.toByte()), byteArrayOf(0, 1),
            byteArrayOf(0, 0, 0x80.toByte()), ByteArray(33) { 1 }, byteArrayOf(0) + ByteArray(33) { 0x80.toByte() },
            order.toByteArray(), order.add(BigInteger.ONE).toByteArray(),
        )
        for (value in invalid) {
            refused(sequence(integer(value), integer(byteArrayOf(1))))
            refused(sequence(integer(byteArrayOf(1)), integer(value)))
        }
    }

    @Test fun malformedLengthsTagsExtraIntegersAndTrailingBytesAreRefused() {
        val valid = sequence(integer(byteArrayOf(1)), integer(byteArrayOf(2)))
        for (end in valid.indices) refused(valid.copyOfRange(0, end))
        refused(valid + byteArrayOf(0))
        refused(sequence(integer(byteArrayOf(1)), integer(byteArrayOf(2)), integer(byteArrayOf(3))))
        for (at in listOf(0, 2, 5)) refused(valid.copyOf().also { it[at] = 0x04 })
        for (at in listOf(1, 3, 6)) {
            refused(valid.copyOf().also { it[at] = 0x7f })
            refused(valid.copyOf().also { it[at] = 0x80.toByte() })
        }
        refused(byteArrayOf(0x30, 0x81.toByte(), 6) + valid.drop(2).toByteArray())
    }

    private fun refused(der: ByteArray) {
        try { derToRaw(der); fail("Accepted malformed DER: ${der.joinToString { "%02x".format(it) }}") }
        catch (_: IllegalArgumentException) { }
    }

    private fun integer(value: ByteArray) = byteArrayOf(2, value.size.toByte()) + value
    private fun sequence(vararg values: ByteArray): ByteArray {
        val body = values.fold(byteArrayOf()) { result, value -> result + value }
        return byteArrayOf(0x30, body.size.toByte()) + body
    }
}
