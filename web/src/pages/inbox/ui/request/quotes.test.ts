// @vitest-environment jsdom
import { onOneLine, partWith, quoteOf, showWords, withQuote } from './quotes'

const bodyOf = (html: string): HTMLElement => {
  const body = document.createElement('div')
  body.innerHTML = html
  return body
}

describe('words of a request in a comment', () => {
  it('are the first line of the draft, in either language’s quotes, and are read back from it', () => {
    expect(quoteOf(withQuote('“two agents”', 'Why two?'))).toEqual({ words: 'two agents', rest: 'Why two?' })
    expect(quoteOf(withQuote('「2 人」', 'なぜ？'))).toEqual({ words: '2 人', rest: 'なぜ？' })
    // Sent with nothing under it, the line has lost its end.
    expect(quoteOf('“two agents”')).toEqual({ words: 'two agents', rest: '' })
  })

  it('are none where the first line is not a quote and nothing else', () => {
    expect(quoteOf('Why “two agents”?')).toBeUndefined()
    expect(quoteOf('“two agents” is too many')).toBeUndefined()
    expect(quoteOf('Why?\n“two agents”')).toBeUndefined()
  })

  it('are put on one line', () => {
    expect(onOneLine('  two\n\n agents ')).toBe('two agents')
  })

  it('are found in the smallest part that has them, over two parts too', () => {
    const body = bodyOf('<section><p>First two agents.</p><p>Then one more.</p></section><p>Other</p>')
    expect(partWith(body, 'two agents')?.textContent).toBe('First two agents.')
    expect(partWith(body, 'agents. Then one')?.tagName).toBe('SECTION')
    expect(partWith(body, 'three agents')).toBeUndefined()
    expect(partWith(body, ' ')).toBeUndefined()
    expect(partWith(null, 'two agents')).toBeUndefined()
  })

  it('open the closed document that holds them when they are shown', () => {
    const body = bodyOf('<details><summary>Read</summary><p>In the document</p></details><details><summary>Other</summary></details>')
    showWords(body, 'the document')
    expect([...body.querySelectorAll('details')].map((one) => one.open)).toEqual([true, false])
  })
})
