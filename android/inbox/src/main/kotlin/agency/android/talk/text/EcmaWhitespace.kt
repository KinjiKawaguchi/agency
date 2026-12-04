package agency.android.talk.text

/** The web field uses ECMAScript trim/\s, which differs from node Unicode White_Space. */
internal fun isEcmaWhitespace(char: Char): Boolean = when (char.code) {
    in 0x0009..0x000D, 0x0020, 0x00A0, 0x1680, in 0x2000..0x200A,
    0x2028, 0x2029, 0x202F, 0x205F, 0x3000, 0xFEFF -> true
    else -> false
}
