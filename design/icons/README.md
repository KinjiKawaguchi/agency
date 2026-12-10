# The icon set

`icons.svg` is the one source of the icons of every client: 32 icons and 3 state marks, drawn as `<symbol>`s on a 24 x 24 grid (line 1.5, round ends and joins, `currentColor`, one soft fill of 13% on the main shape). The web builds them into one sprite (`web/src/icons`); the iPhone and Android apps carry the same drawings as vector assets (an asset catalog and vector drawables), never a different symbol set.

Each symbol has an id (`i-<name>` for an icon, `state-<kind>` for a state mark), a `<title>` (the word of the glossary, in Japanese: the hover word and the name a screen reader says) and a `<desc>` (the meaning). `seal`, `comment`, `resend` and `discard` are drawn and not adopted: the controls they would stand for stay word buttons (決める, コメントする, 再送信, 破棄, 署名して送る), so no client uses them.

## When a control is an icon

1. A reversible or self-evident action is an icon-only button, whose word is its title and its aria-label (search, filter, sort, add, close, back, more, send, voice, edit, remove, refresh, copy, open elsewhere).
2. Deciding, signing, changing the organization and deleting are word buttons.
3. A state or a count is an icon and a number, never a sentence.
4. Names (people, teams, units, tasks) and tab names stay words.
5. One meaning, one drawing.

## Drawing

The icon is 20 px in a control (30 px in a catalog) and its touch target is 44 px on a phone. On a filled button the soft fill is 0.3.

## State marks

Working is a filled dot, idle a ring, not running a dashed ring with the person or agent icon at 50% opacity; never colour alone, and the same marks for people and agents. The mark is 9 px, centred on the bottom-right corner of the icon, with a 1.5 px ring in the panel colour. Its words (作業中, 待機中, 起動していません) are shown on a person's or an agent's own screen; lists and trees show the mark alone.
