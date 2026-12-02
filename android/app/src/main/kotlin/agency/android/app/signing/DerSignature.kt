package agency.android.app.signing

import java.math.BigInteger

private val p256Order = BigInteger("ffffffff00000000ffffffffffffffffbce6faada7179e84f3b9cac2fc632551", 16)

/** Only the canonical DER SEQUENCE of two positive P-256 scalars; output uses low-s; verification belongs to Rust. */
internal fun derToRaw(der: ByteArray): ByteArray {
    require(der.size in 8..72 && der[0] == 0x30.toByte() && der[1].toInt() == der.size - 2)
    val (r, afterR) = readScalar(der, 2)
    val (s, afterS) = readScalar(der, afterR)
    require(afterS == der.size)
    val value = BigInteger(1, s)
    val low = if (value > p256Order.shiftRight(1)) p256Order.subtract(value) else value
    val bytes = low.toByteArray()
    return r + ByteArray(32 - bytes.size) + bytes
}

private fun readScalar(der: ByteArray, start: Int): Pair<ByteArray, Int> {
    require(start + 2 <= der.size && der[start] == 0x02.toByte())
    val size = der[start + 1].toInt()
    val end = start + 2 + size
    require(size in 1..33 && end <= der.size)
    val integer = der.copyOfRange(start + 2, end)
    require(integer[0].toInt() >= 0)
    require(size == 1 || integer[0] != 0.toByte() || integer[1].toInt() < 0)
    val significant = if (integer[0] == 0.toByte()) integer.drop(1).toByteArray() else integer
    require(significant.size <= 32)
    val value = BigInteger(1, integer)
    require(value.signum() > 0 && value < p256Order)
    return (ByteArray(32 - significant.size) + significant) to end
}
