"""The functions and macros that are written inside the body of another function or macro, in a Rust source (agency#1910).

cargo-mutants lists a mutant for a function's whole body, nested functions included, but makes none of a nested function that carries
`mutants::skip` or of the body of a `macro_rules!`. So a line of such an item is in the span of the outer function's mutant and judged by
nothing. mutants_unjudged.py asks where these items are, so that a line in one counts only when the item has mutants of its own.

This reads tokens, not text: comments (nested block comments too), strings, raw strings, character literals and lifetimes are told apart,
so a brace or the word `fn` inside one is not code. It does not parse Rust beyond the braces of an item: the first `{` of a function after its
parameters is its body (a const generic expression in braces would fool it).
"""
from __future__ import annotations

import re
from typing import NamedTuple

RAW_STRING = re.compile(r'(?:br|cr|r)(#*)"')
RAW_IDENTIFIER = re.compile(r"r#[A-Za-z_]\w*")
IDENTIFIER = re.compile(r"[A-Za-z_]\w*")
NUMBER = re.compile(r"\d[\w.]*")
OPENERS = {"(": ")", "[": "]", "{": "}"}
QUALIFIERS = {"pub", "async", "const", "unsafe", "extern", "default"}


class Token(NamedTuple):
    kind: str  # "id", "lit" (a string, a character, a number, a lifetime) or "punct"
    text: str
    line: int


class Item(NamedTuple):
    """A function (`fn`) or a `macro_rules!` with a body: its name, the lines it takes (attributes and qualifiers included), and where it is."""

    kind: str
    name: str
    first_line: int
    last_line: int
    keyword: int  # the index of its keyword among the tokens
    open: int  # the index of the opening delimiter of its body
    close: int  # and of the closing one


def skip_string(source: str, start: int) -> int:
    """Where the string literal that opens at `start` (a double quote) ends, after its closing quote."""
    index = start + 1
    while index < len(source) and source[index] != '"':
        index += 2 if source[index] == "\\" else 1
    return index + 1


def skip_char_or_lifetime(source: str, start: int) -> tuple[int, str]:
    """(the end, "lit") of the character literal or the lifetime that opens at `start` (a single quote)."""
    if source[start + 1 : start + 2] == "\\":
        index = start + 3
        while index < len(source) and source[index] != "'":
            index += 1
        return index + 1, "lit"
    if source[start + 2 : start + 3] == "'":
        return start + 3, "lit"
    match = IDENTIFIER.match(source, start + 1)
    return (match.end() if match else start + 1), "lit"


def skip_block_comment(source: str, start: int) -> int:
    depth, index = 1, start + 2
    while index < len(source) and depth:
        if source.startswith("/*", index):
            depth, index = depth + 1, index + 2
        elif source.startswith("*/", index):
            depth, index = depth - 1, index + 2
        else:
            index += 1
    return index


def lex(source: str) -> list[Token]:
    tokens: list[Token] = []
    index, line = 0, 1
    while index < len(source):
        char = source[index]
        end, kind = index + 1, "punct"
        if char.isspace():
            line += char == "\n"
            index += 1
            continue
        if source.startswith("//", index):
            newline = source.find("\n", index)
            end, kind = (len(source) if newline < 0 else newline), "comment"
        elif source.startswith("/*", index):
            end, kind = skip_block_comment(source, index), "comment"
        elif (raw := RAW_STRING.match(source, index)):
            closing = source.find('"' + raw.group(1), raw.end())
            end, kind = (closing + 1 + len(raw.group(1)) if closing >= 0 else len(source)), "lit"
        elif char == '"':
            end, kind = skip_string(source, index), "lit"
        elif char == "'":
            end, kind = skip_char_or_lifetime(source, index)
        elif (word := RAW_IDENTIFIER.match(source, index) or IDENTIFIER.match(source, index)):
            end, kind = word.end(), "id"
        elif (number := NUMBER.match(source, index)):
            end, kind = number.end(), "lit"
        text = source[index:end]
        if kind != "comment":
            tokens.append(Token(kind, text, line))
        line += text.count("\n")
        index = end
    return tokens


def delimiters(tokens: list[Token]) -> dict[int, int]:
    """For each opening ( [ { the index of its closing one, and for each closing one the index of its opening one."""
    pairs: dict[int, int] = {}
    stack: list[int] = []
    for index, token in enumerate(tokens):
        if token.kind != "punct":
            continue
        if token.text in OPENERS:
            stack.append(index)
        elif token.text in OPENERS.values() and stack:
            opening = stack.pop()
            pairs[opening], pairs[index] = index, opening
    return pairs


def first_token_of_item(tokens: list[Token], keyword: int, pairs: dict[int, int]) -> int:
    """The index where an item starts: its attributes, `pub(crate)`, `async`, `unsafe`, `extern "C"` and the like come before its keyword."""
    start = keyword
    while start > 0:
        before = tokens[start - 1]
        if before.kind == "id" and before.text in QUALIFIERS or before.kind == "lit":
            start -= 1
        elif before.text == ")" and start - 1 in pairs and pairs[start - 1] > 0 and tokens[pairs[start - 1] - 1].text == "pub":
            start = pairs[start - 1] - 1
        elif before.text == "]" and start - 1 in pairs and pairs[start - 1] > 0 and tokens[pairs[start - 1] - 1].text in ("#", "!"):
            opening = pairs[start - 1]
            start = opening - 2 if tokens[opening - 1].text == "!" and opening > 1 else opening - 1
        else:
            break
    return start


def body_of_function(tokens: list[Token], keyword: int, pairs: dict[int, int]) -> int | None:
    """The index of the `{` that opens the body of the function whose `fn` is at `keyword`; None for a declaration that ends in `;`."""
    index = keyword + 2
    while index < len(tokens):
        text = tokens[index].text
        if tokens[index].kind == "punct" and text in ("(", "["):
            index = pairs.get(index, index)
        elif tokens[index].kind == "punct" and text == "{":
            return index
        elif tokens[index].kind == "punct" and text == ";":
            return None
        index += 1
    return None


def items(source: str) -> list[Item]:
    """Every function and `macro_rules!` of the source that has a body, nested or not."""
    tokens = lex(source)
    pairs = delimiters(tokens)
    found: list[Item] = []
    for index, token in enumerate(tokens):
        if token.kind != "id" or index + 2 >= len(tokens):
            continue
        name, opening = None, None
        if token.text == "fn" and tokens[index + 1].kind == "id":
            name, opening = tokens[index + 1].text, body_of_function(tokens, index, pairs)
        elif token.text == "macro_rules" and tokens[index + 1].text == "!" and tokens[index + 2].kind == "id" and index + 3 < len(tokens):
            name = tokens[index + 2].text
            opening = index + 3 if tokens[index + 3].text in OPENERS else None
        if name is None or opening is None or opening not in pairs:
            continue
        first = first_token_of_item(tokens, index, pairs)
        found.append(Item("fn" if token.text == "fn" else "macro", name, tokens[first].line, tokens[pairs[opening]].line, index, opening, pairs[opening]))
    return found


def nested_items(source: str) -> list[Item]:
    """The items written inside the body of another item of the source (a method of an `impl` is not: the `impl` is not a function)."""
    everything = items(source)
    return [item for item in everything if any(outer.open < item.keyword < outer.close for outer in everything)]
