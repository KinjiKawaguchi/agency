import fc from 'fast-check'
import { PEER_TEXT_MOST, peerText } from './peerText'

const graphemes = (text: string): number => [...new Intl.Segmenter('en', { granularity: 'grapheme' }).segment(text)].length

describe('a sentence another node wrote', () => {
  it('is drawn as it is when it is short and on one line', () => {
    expect(peerText('The node did not answer.')).toBe('The node did not answer.')
  })

  it('is cut at 200 characters and ends with an ellipsis, and 200 are kept whole', () => {
    expect(peerText('a'.repeat(PEER_TEXT_MOST))).toBe('a'.repeat(PEER_TEXT_MOST))
    expect(peerText('a'.repeat(PEER_TEXT_MOST + 1))).toBe(`${'a'.repeat(PEER_TEXT_MOST)}…`)
  })

  it('is on one line, and a hidden character is a question mark', () => {
    expect(peerText('first\nsecond\t third')).toBe('first second third')
    expect(peerText(`safe ${String.fromCharCode(0x202e)}gnp.exe`)).toBe('safe ?gnp.exe')
  })

  it('keeps markup and a link as the text it is: nothing here makes an element of it', () => {
    expect(peerText('<a href="https://example.test">pay</a> **now**')).toBe('<a href="https://example.test">pay</a> **now**')
  })

  it('does not cut a flag or a family in the middle', () => {
    const family = '👨‍👩‍👧‍👦'
    expect(peerText(`${'a'.repeat(PEER_TEXT_MOST - 1)}${family}b`)).toBe(`${'a'.repeat(PEER_TEXT_MOST - 1)}${family}…`)
  })

  it('is cut for a text of a very long single character, and says so', () => {
    expect(peerText(`e${'́'.repeat(10_000)}`).endsWith('…')).toBe(true)
  })

  it('is, whatever it says, at most 200 characters and an ellipsis, on one line, and the same when drawn again', () => {
    fc.assert(
      fc.property(fc.string({ unit: 'binary', maxLength: 600 }), (given) => {
        const shown = peerText(given)
        expect(graphemes(shown)).toBeLessThanOrEqual(PEER_TEXT_MOST + 1)
        expect(shown).not.toMatch(new RegExp('[\\n\\r\\t\\u2028\\u2029\\u202E]', 'u'))
        expect(peerText(shown)).toBe(shown)
      }),
    )
  })
})
