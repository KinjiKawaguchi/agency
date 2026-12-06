package agency.android.client.fuzz

/**
 * What a node could send in place of a value, and what a fault could make of a value it did send. Every pool is fixed, so the same seed makes the same
 * input everywhere.
 */
internal object Pools {
    /** Numbers a decoder must take or refuse: the edges of the 64-bit integers, past them, doubles that overflow or underflow, and a sign without a value. */
    val numbers = listOf(
        "0", "-0", "1", "-1", "0.1", "-1.5e10", "1.5", "2147483647", "2147483648", "-2147483648", "-2147483649", "4294967295", "4294967296",
        "9007199254740993", "9223372036854775807", "9223372036854775808", "-9223372036854775808", "-9223372036854775809",
        "18446744073709551615", "18446744073709551616", "123456789012345678901234567890", "1.7976931348623157e308", "4.9e-324",
        "1e999", "-1e999", "1e-999", "1E400", "0e0", "1e308", "0.000000000000000000000000000001", "99999999999999999999999999999999999999.9",
    )

    /** Text that is not a JSON value, in the places where a value stands. */
    val notJson = listOf(
        "NaN", "Infinity", "-Infinity", "01", "+1", ".5", "1.", "0x10", "1e", "--1", "'text'", "undefined", "tru", "nul", "[", "]", "{", "}", ",", ":", "\"", "\\", "//", "/*",
    )

    private fun quoted(inner: String): ByteArray = ("\"" + inner + "\"").toByteArray(Charsets.UTF_8)

    /**
     * Strings that break what reads text: escapes of surrogates that are alone or in the wrong order, a null character, an escape that is cut or has no
     * meaning, bytes that are not UTF-8 (overlong, a surrogate written in UTF-8, past U+10FFFF, cut in the middle), and characters that change how text is shown.
     */
    val rawStrings: List<ByteArray> = listOf(
        quoted("""\ud800"""), quoted("""\udc00"""), quoted("""\ud800\ud800"""), quoted("""\udc00\ud800"""), quoted("""a\ud800b"""), quoted("""\ud83d"""),
        quoted("""\ud83dA"""), quoted("""😀"""), quoted("""􏿿"""), quoted("""\u0000"""), quoted("""a\u0000b"""), quoted("""\u"""),
        quoted("""\u12"""), quoted("""\uZZZZ"""), quoted("""\x41"""), quoted("""\"""), quoted("""\/"""), quoted("""\U0041"""), quoted("""\ud800\"""),
        byteArrayOf(0x22, 0xC0.toByte(), 0xAF.toByte(), 0x22), byteArrayOf(0x22, 0xFF.toByte(), 0xFE.toByte(), 0x22), byteArrayOf(0x22, 0xED.toByte(), 0xA0.toByte(), 0x80.toByte(), 0x22),
        byteArrayOf(0x22, 0xF4.toByte(), 0x90.toByte(), 0x80.toByte(), 0x80.toByte(), 0x22), byteArrayOf(0x22, 0xE2.toByte(), 0x82.toByte(), 0x22), byteArrayOf(0x22, 0xC3.toByte(), 0x22),
        byteArrayOf(0x22, 0x80.toByte(), 0x22), byteArrayOf(0x22, 0x0A, 0x22), byteArrayOf(0x22, 0x09, 0x22), byteArrayOf(0x22, 0x00, 0x22), byteArrayOf(0x22, 0x1F, 0x22),
        "\"‮evil‬\"".toByteArray(), "\"‍‍‍\"".toByteArray(), "\"﻿text\"".toByteArray(), "\"é́́́\"".toByteArray(),
        "\"👩‍💻️\"".toByteArray(), "\"🏴󠁧󠁢󠁥󠁮󠁧󠁿\"".toByteArray(),
        "\"￿￾\u0085  \"".toByteArray(), "\"\"".toByteArray(),
    )

    /** Short values of every kind, put in place of the one that was there. */
    val wrongValues: List<Tree> = listOf(
        Tree.Null, Tree.Bool(true), Tree.Bool(false), Tree.Num("0"), Tree.Num("-1"), Tree.Num("1.5"), Tree.Str(""), Tree.Str("x"), Tree.Str("2026-12-04T00:00:00Z"),
        Tree.Arr(emptyList()), Tree.Obj(emptyList()), Tree.Arr(listOf(Tree.Null)), Tree.Arr(listOf(Tree.Str("x"))), Tree.Obj(listOf("x" to Tree.Null)),
    )

    /** A string or a run of brackets of a size that could slow or break a reader. */
    fun big(random: FuzzRandom): Tree {
        val size = random.pick(listOf(1_000, 10_000, 100_000, 400_000))
        return Tree.raw(when (random.below(6)) {
            0 -> "\"" + "a".repeat(size) + "\""
            1 -> "\"" + "漢".repeat(size / 3) + "\""
            2 -> "\"" + """😀""".repeat(size / 12) + "\""
            3 -> "\"" + "é".repeat(size / 3) + "\""
            4 -> "[" + "1,".repeat(size / 2) + "1]"
            else -> "\"" + """A""".repeat(size / 6) + "\""
        })
    }

    /** Arrays or objects inside each other, deeper than any reader's limit may be. */
    fun deep(random: FuzzRandom): Tree {
        val depth = random.pick(listOf(16, 64, 128, 511, 512, 513, 600, 1_000, 5_000, 50_000, 200_000))
        val (open, close) = when (random.below(3)) {
            0 -> "[" to "]"
            1 -> "{\"a\":" to "}"
            else -> (if (random.chance(50)) "[" else "{\"a\":") to (if (random.chance(50)) "]" else "}")
        }
        val tail = random.pick(listOf("1", "null", "\"x\"", ""))
        return Tree.raw(open.repeat(depth) + tail + close.repeat(depth))
    }
}

internal enum class Mutation {
    DropMember, WrongType, HugeNumber, NotJsonValue, DeepNesting, BigValue, BadString, Splice, RenameKey, DuplicateKey, EmptyContainer, SwapValues, NullAll;

    /** The tree after one change of this kind. [others] are the trees of the case's other fixtures, whose values are put in where they do not belong. */
    fun applied(tree: Tree, others: List<Tree>, random: FuzzRandom): Tree {
        val paths = tree.paths()
        val path = random.pick(paths)
        return when (this) {
            DropMember -> tree.removing(path)
            WrongType -> random.pick(Pools.wrongValues).let { value -> tree.changing(path) { value } }
            HugeNumber -> random.pick(Pools.numbers).let { number -> tree.changing(path) { Tree.Num(number) } }
            NotJsonValue -> random.pick(Pools.notJson).let { text -> tree.changing(path) { Tree.raw(text) } }
            DeepNesting -> Pools.deep(random).let { nested -> tree.changing(path) { nested } }
            BigValue -> Pools.big(random).let { big -> tree.changing(path) { big } }
            BadString -> random.pick(Pools.rawStrings).let { bytes -> tree.changing(path) { Tree.Raw(bytes) } }
            Splice -> if (others.isEmpty()) tree else {
                val donor = random.pick(others)
                val piece = donor.valueAt(random.pick(donor.paths())) ?: Tree.Null
                tree.changing(path) { piece }
            }
            RenameKey -> random.pick(listOf("", " ", "\u0000", "ID", "Id", "idd", "id ", "😀", "__proto__", "constructor")).let { name ->
                tree.changing(path.dropLast(1)) { parent ->
                    val index = path.lastOrNull()
                    if (parent is Tree.Obj && index != null && index in parent.members.indices)
                        Tree.Obj(parent.members.mapIndexed { at, member -> if (at == index) name to member.second else member })
                    else parent
                }
            }
            DuplicateKey -> tree.changing(path.dropLast(1)) { parent ->
                val index = path.lastOrNull()
                if (parent is Tree.Obj && index != null && index in parent.members.indices) Tree.Obj(parent.members + parent.members[index]) else parent
            }
            EmptyContainer -> tree.changing(path) { value ->
                when (value) { is Tree.Arr -> Tree.Arr(emptyList()); is Tree.Obj -> Tree.Obj(emptyList()); else -> value }
            }
            SwapValues -> {
                val other = random.pick(paths)
                val first = tree.valueAt(path) ?: Tree.Null
                val second = tree.valueAt(other) ?: Tree.Null
                tree.changing(path) { second }.changing(other) { first }
            }
            NullAll -> tree.changing(path) { value ->
                when (value) {
                    is Tree.Arr -> Tree.Arr(value.items.map { Tree.Null })
                    is Tree.Obj -> Tree.Obj(value.members.map { it.first to Tree.Null })
                    else -> value
                }
            }
        }
    }
}

// MARK: Whole inputs

internal object FuzzInput {
    /** What a node might send that is no fixture, with the member names the case's fixtures use. */
    fun random(keys: List<String>, random: FuzzRandom, depth: Int = 0): Tree = when (random.below(if (depth >= 5) 6 else 9)) {
        0 -> Tree.Null
        1 -> Tree.Bool(random.chance(50))
        2 -> Tree.Num(if (random.chance(60)) random.between(-1_000_000, 1_000_000).toString() else random.pick(Pools.numbers))
        3 -> Tree.Str(random.pick(listOf("", "a", "team-1", "2026-12-04T09:30:00Z", "2026-12-04T09:30:00.123456789+09:00", "0", "-", "😀", "‮", "Zoë", "1.2.3", "9999999999.0.0")))
        4 -> Tree.Raw(random.pick(Pools.rawStrings))
        5 -> Tree.Num(random.between(-1_000_000, 1_000_000).toString() + "." + random.between(0, 999_999))
        6 -> Tree.Arr((0 until random.below(4)).map { random(keys, random, depth + 1) })
        else -> Tree.Obj((0 until random.below(6)).map {
            (if (random.chance(80) && keys.isNotEmpty()) random.pick(keys) else random.pick(listOf("x", "", "id", "name", "\u0000"))) to random(keys, random, depth + 1)
        })
    }

    /** The bytes of one case for a surface with these fixtures. */
    fun make(fixtures: List<Tree>, keys: List<String>, random: FuzzRandom): ByteArray {
        if (fixtures.isEmpty() || random.chance(15)) return random(keys, random).bytes()
        var tree = random.pick(fixtures)
        repeat(1 + random.below(3)) { tree = random.pick(Mutation.entries).applied(tree, fixtures, random) }
        var bytes = tree.bytes()
        if (random.chance(12)) bytes = corrupt(bytes, random)
        return bytes
    }

    /** A cut, a changed byte, an inserted byte or a prefix, on the text as it stands. */
    fun corrupt(bytes: ByteArray, random: FuzzRandom): ByteArray {
        if (bytes.isEmpty()) return byteArrayOf('{'.code.toByte())
        val place = random.below(bytes.size)
        return when (random.below(6)) {
            0 -> bytes.copyOfRange(0, place)
            1 -> bytes.copyOf().also { it[place] = random.byte() }
            2 -> bytes.copyOfRange(0, place) + random.byte() + bytes.copyOfRange(place, bytes.size)
            3 -> byteArrayOf(0xEF.toByte(), 0xBB.toByte(), 0xBF.toByte()) + bytes
            4 -> "  \n".toByteArray() + bytes + bytes
            else -> bytes.copyOfRange(place, bytes.size)
        }
    }
}

// MARK: Every value at its edges

/**
 * The inputs that need no luck: each value of a fixture in turn taken out, put as each kind of value, and, when it is a number or a text, as each of the
 * worst ones; and each list or object of numbers with all its numbers at the worst at once. Random cases find what this does not think of, and this
 * finds, on every run, what a random case may miss.
 */
internal object Edges {
    val numbers = listOf("9223372036854775807", "9223372036854775808", "2147483648", "-2147483649", "1e19", "-1", "9007199254740993", "1e308")

    val strings: List<ByteArray> = listOf(
        """"\ud800"""", """"\udc00"""", """"\udc00\ud800"""", """"a\u0000b"""", """"\ud83dA"""", """"\u12"""",
    ).map { it.toByteArray() } + listOf(
        byteArrayOf(0x22, 0xC0.toByte(), 0xAF.toByte(), 0x22), byteArrayOf(0x22, 0xED.toByte(), 0xA0.toByte(), 0x80.toByte(), 0x22),
        byteArrayOf(0x22, 0xF4.toByte(), 0x90.toByte(), 0x80.toByte(), 0x80.toByte(), 0x22), "\"‮‍﻿\"".toByteArray(),
    )

    fun inputs(tree: Tree): List<Tree> {
        val found = mutableListOf<Tree>()
        for (number in numbers) found += settingAllNumbers(tree, number)
        for (path in tree.paths()) {
            if (path.isNotEmpty()) found += tree.removing(path)
            val value = tree.valueAt(path) ?: continue
            for (other in Pools.wrongValues) found += tree.changing(path) { other }
            when {
                value is Tree.Num -> for (number in numbers) found += tree.changing(path) { Tree.Num(number) }
                value is Tree.Str -> for (text in strings) found += tree.changing(path) { Tree.Raw(text) }
                value is Tree.Arr && value.items.isNotEmpty() ->
                    for (number in numbers) found += tree.changing(path) { Tree.Arr(value.items.map { Tree.Num(number) }) }
                value is Tree.Obj && value.members.isNotEmpty() ->
                    for (number in numbers) found += tree.changing(path) { Tree.Obj(value.members.map { it.first to Tree.Num(number) }) }
            }
        }
        return found
    }

    private fun settingAllNumbers(tree: Tree, number: String): Tree = when (tree) {
        is Tree.Num -> Tree.Num(number)
        is Tree.Arr -> Tree.Arr(tree.items.map { settingAllNumbers(it, number) })
        is Tree.Obj -> Tree.Obj(tree.members.map { it.first to settingAllNumbers(it.second, number) })
        else -> tree
    }
}
