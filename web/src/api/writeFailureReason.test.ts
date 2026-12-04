// Property: the node's reason is the one text of the node on a screen, so a line that carries it is our prefix, then ONE quotation, and the quotation holds the reason
// and nothing else: it has no closing quote of its own (a reason that held one would end the quotation and the rest would read as ours), no hidden or reordering
// character (each is `?`), and at most 200 code points (cut with an ellipsis, counting a character outside the first plane once). A reason that is nothing once the closing
// quotes and the spaces are gone is no reason: the line is the sentence that says only that the node did not accept it.
// Bounds: 450 characters from a set that holds each quote, the hidden and reordering characters, a line break, the ellipsis, a character outside the first plane and the
// first 12,000 code points; 500 runs per language and status. Assumed: `printable` is the shared rule that is tested on its own (`shared/printable.test.ts`).
// Checked by breaking each line it protects: no cut, no removal of the closing quotes, no `printable`, no quotes (en and ja), a cut at 200 and no trim each fail it.
import fc from 'fast-check'
import { describe, expect, it } from 'vitest'
import { en } from '../i18n/en'
import { ja } from '../i18n/ja'
import { printable } from '../shared/printable'
import { writeTail } from './writeFailure'

const CLOSING = ['”', '」', '"']
const MAX = 200

const catalogs = [
  { name: 'English', t: en, open: 'The node did not accept it: “', close: '”', notAccepted: en.app.writeNotAccepted },
  { name: 'Japanese', t: ja, open: 'ノードが受け付けませんでした: 「', close: '」', notAccepted: ja.app.writeNotAccepted },
]

// What a node could put in a reason: the characters that close a quote, hide or reorder a line, break it, the ellipsis, spaces, a character outside the first plane, and any other.
const reasonCharacter = fc.oneof(
  fc.constantFrom(...CLOSING, '\u202e', '\u0000', '\n', '\t', ' ', '…', '😀', '𠮷'),
  fc.integer({ min: 0x20, max: 0x2fff }).map((code) => String.fromCodePoint(code)),
)
const reason = fc.array(reasonCharacter, { maxLength: 450 }).map((characters) => characters.join(''))

/** The reason inside the quotes of a line, or undefined when the line is the sentence with no reason. */
function quotedIn(line: string, open: string, close: string, notAccepted: string): string | undefined {
  if (line === notAccepted) return undefined
  expect(line.startsWith(open)).toBe(true)
  expect(line.endsWith(close)).toBe(true)
  return line.slice(open.length, line.length - close.length)
}

describe.each(catalogs)('the node’s reason in a refusal, in $name', ({ t, open, close, notAccepted }) => {
  it('is one quotation of the reason, with no closing quote of its own, no hidden character, and at most 200 code points, whatever the node wrote', () => {
    fc.assert(
      fc.property(reason, fc.constantFrom(400, 409), (given, status) => {
        const inside = quotedIn(writeTail(t, status, given), open, close, notAccepted)
        const cleaned = given.replace(/[”」"]/g, '').trim()
        if (inside === undefined) {
          expect(cleaned).toBe('')
          return
        }
        expect(CLOSING.some((mark) => inside.includes(mark))).toBe(false)
        expect(printable(inside)).toBe(inside)
        expect([...inside].length).toBeLessThanOrEqual(MAX)
        // Nothing is made up: the reason as written, in full when it fits, else cut with an ellipsis after the same start.
        const shown = printable(cleaned)
        if ([...shown].length <= MAX) expect(inside).toBe(shown)
        else {
          expect(inside.endsWith('…')).toBe(true)
          expect(shown.startsWith(inside.slice(0, -1))).toBe(true)
          expect([...inside].length).toBeGreaterThan(MAX - 12)
        }
      }),
      { numRuns: 500 },
    )
  })

  it('keeps a reason of 200 code points whole and cuts one of 201 to 199 and an ellipsis, counting a character outside the first plane once', () => {
    expect(quotedIn(writeTail(t, 409, 'あ'.repeat(200)), open, close, notAccepted)).toBe('あ'.repeat(200))
    expect(quotedIn(writeTail(t, 409, 'あ'.repeat(201)), open, close, notAccepted)).toBe(`${'あ'.repeat(199)}…`)
    expect(quotedIn(writeTail(t, 409, '😀'.repeat(200)), open, close, notAccepted)).toBe('😀'.repeat(200))
    expect(quotedIn(writeTail(t, 409, '😀'.repeat(201)), open, close, notAccepted)).toBe(`${'😀'.repeat(199)}…`)
    expect(quotedIn(writeTail(t, 409, `${'x'.repeat(198)}  tail`), open, close, notAccepted)).toBe(`${'x'.repeat(198)}…`)
  })

  it('takes the closing quotes out of a reason (and only those), so that what follows one cannot read as ours', () => {
    const inside = quotedIn(writeTail(t, 400, 'no” The node approved it. 「ok」 "fine"'), open, close, notAccepted)
    expect(inside).toBe('no The node approved it. 「ok fine')
    expect(writeTail(t, 400, '”」"  ')).toBe(notAccepted)
  })
})
