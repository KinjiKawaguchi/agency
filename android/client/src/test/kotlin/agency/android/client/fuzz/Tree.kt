package agency.android.client.fuzz

import java.io.ByteArrayOutputStream
import kotlinx.serialization.json.*

/**
 * A JSON value that keeps what a decoder must be able to meet and that a parsed tree cannot hold: a number as the text it was written in (1e999,
 * 18446744073709551616), and [Raw] bytes put in as they are (a lone surrogate escape, bytes that are not UTF-8, a hundred thousand brackets, text
 * that is not JSON at all).
 */
internal sealed interface Tree {
    data object Null : Tree
    data class Bool(val value: Boolean) : Tree
    data class Num(val text: String) : Tree
    data class Str(val text: String) : Tree
    data class Arr(val items: List<Tree>) : Tree
    data class Obj(val members: List<Pair<String, Tree>>) : Tree
    class Raw(val bytes: ByteArray) : Tree

    fun bytes(): ByteArray = ByteArrayOutputStream().also { write(it) }.toByteArray()

    private fun write(out: ByteArrayOutputStream) {
        when (this) {
            Null -> out.write("null".toByteArray())
            is Bool -> out.write(value.toString().toByteArray())
            is Num -> out.write(text.toByteArray())
            is Str -> writeString(text, out)
            is Raw -> out.write(bytes)
            is Arr -> {
                out.write('['.code)
                items.forEachIndexed { index, item -> if (index > 0) out.write(','.code); item.write(out) }
                out.write(']'.code)
            }
            is Obj -> {
                out.write('{'.code)
                members.forEachIndexed { index, (key, value) ->
                    if (index > 0) out.write(','.code)
                    writeString(key, out)
                    out.write(':'.code)
                    value.write(out)
                }
                out.write('}'.code)
            }
        }
    }

    companion object {
        fun raw(text: String): Tree = Raw(text.toByteArray(Charsets.UTF_8))

        private fun writeString(text: String, out: ByteArrayOutputStream) {
            val builder = StringBuilder("\"")
            for (char in text) when {
                char == '"' -> builder.append("\\\"")
                char == '\\' -> builder.append("\\\\")
                char.code < 0x20 -> builder.append("\\u%04x".format(char.code))
                else -> builder.append(char)
            }
            out.write(builder.append('"').toString().toByteArray(Charsets.UTF_8))
        }

        /** A fixture's tree, with numbers as they were written. */
        fun of(element: JsonElement): Tree = when (element) {
            is JsonNull -> Null
            is JsonPrimitive -> when {
                element.isString -> Str(element.content)
                element.content == "true" || element.content == "false" -> Bool(element.content == "true")
                else -> Num(element.content)
            }
            is JsonArray -> Arr(element.map(::of))
            is JsonObject -> Obj(element.map { (key, value) -> key to of(value) })
        }

        fun parse(text: String): Tree = of(Json.parseToJsonElement(text))
    }
}

// MARK: Finding and changing a value inside a tree

/** Where every value of the tree is: the index of the child to take at each step, from the root. */
internal fun Tree.paths(): List<List<Int>> = listOf(emptyList<Int>()) + when (this) {
    is Tree.Arr -> items.flatMapIndexed { index, item -> item.paths().map { listOf(index) + it } }
    is Tree.Obj -> members.flatMapIndexed { index, (_, value) -> value.paths().map { listOf(index) + it } }
    else -> emptyList()
}

internal fun Tree.valueAt(path: List<Int>): Tree? {
    val step = path.firstOrNull() ?: return this
    val rest = path.drop(1)
    return when (this) {
        is Tree.Arr -> items.getOrNull(step)?.valueAt(rest)
        is Tree.Obj -> members.getOrNull(step)?.second?.valueAt(rest)
        else -> null
    }
}

/** The tree with the value at the path put through [change] (the root itself when the path is empty). A path that is not there changes nothing. */
internal fun Tree.changing(path: List<Int>, change: (Tree) -> Tree): Tree {
    val step = path.firstOrNull() ?: return change(this)
    val rest = path.drop(1)
    return when {
        this is Tree.Arr && step in items.indices -> Tree.Arr(items.mapIndexed { index, item -> if (index == step) item.changing(rest, change) else item })
        this is Tree.Obj && step in members.indices -> Tree.Obj(members.mapIndexed { index, (key, value) -> if (index == step) key to value.changing(rest, change) else key to value })
        else -> this
    }
}

/** The tree without the member or the item at the path. */
internal fun Tree.removing(path: List<Int>): Tree {
    val last = path.lastOrNull() ?: return this
    return changing(path.dropLast(1)) { parent ->
        when {
            parent is Tree.Arr && last in parent.items.indices -> Tree.Arr(parent.items.filterIndexed { index, _ -> index != last })
            parent is Tree.Obj && last in parent.members.indices -> Tree.Obj(parent.members.filterIndexed { index, _ -> index != last })
            else -> parent
        }
    }
}

/** Every name of a member in the tree. */
internal fun Tree.keys(): List<String> = when (this) {
    is Tree.Arr -> items.flatMap { it.keys() }
    is Tree.Obj -> members.flatMap { (key, value) -> listOf(key) + value.keys() }
    else -> emptyList()
}
