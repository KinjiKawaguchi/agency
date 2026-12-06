package agency.android.client.fuzz

import java.util.SplittableRandom

/**
 * A generator that gives the same numbers for the same seed on every machine and every JVM (`SplittableRandom` is specified), so that a failing input
 * is made again from the seed, the case's name and its number alone.
 */
internal class FuzzRandom(seed: Long) {
    private val random = SplittableRandom(seed)

    fun below(count: Int): Int = random.nextInt(count)
    fun chance(percent: Int): Boolean = below(100) < percent
    fun between(low: Int, high: Int): Int = low + below(high - low + 1)
    fun <T> pick(items: List<T>): T = items[below(items.size)]
    fun byte(): Byte = random.nextInt(256).toByte()

    companion object {
        /** The generator of one case: the run's seed, the case's name (FNV-1a, the same everywhere) and the number of the case. */
        fun forCase(seed: Long, name: String, index: Int): FuzzRandom {
            var hash = -0x340d631b7bdddcdbL
            for (byte in name.toByteArray(Charsets.UTF_8)) hash = (hash xor (byte.toLong() and 0xff)) * 0x100000001b3L
            return FuzzRandom(seed xor hash xor (index.toLong() * -0x2e4ab5cd2e6d1297L))
        }
    }
}
