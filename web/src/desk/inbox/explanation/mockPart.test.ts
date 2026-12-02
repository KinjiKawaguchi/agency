import { modelOf, MOCK_HTML_LIMIT, wideFlagsOf } from './model'
import type { Explanation } from '../../../api/teamview'

const explanationOf = (parts: unknown[]): Explanation => ({ summary: 'Pick one.', background: { about: '', whyNow: '', ifNobodyDecides: '' }, parts }) as unknown as Explanation
const partsOf = (parts: unknown[]) => modelOf(explanationOf(parts))?.parts

describe('a mock part of an explanation', () => {
  it('keeps the HTML exactly as it was written, with its title and its words', () => {
    const html = '<!doctype html><style>a{color:red}</style><p class="x">Total &amp; <b>more</b> — 日本語</p>\n\t<img src="data:image/gif;base64,AAAA">'
    expect(partsOf([{ type: 'mock', title: 'Screen A', html, fallback: 'A list with two rows.' }])).toEqual([{ kind: 'mock', title: 'Screen A', html, fallback: 'A list with two rows.' }])
  })

  it('does not make the HTML printable: a character that reorders a line is the sandbox’s to deal with, and the words are made printable', () => {
    const html = `<p>a${String.fromCodePoint(0x202e)}b</p>`
    const [part] = partsOf([{ type: 'mock', title: 'T', html, fallback: `in${String.fromCodePoint(0x202e)}voices` }]) ?? []
    expect(part).toMatchObject({ kind: 'mock', html })
    expect(part).toHaveProperty('fallback', 'in?voices')
  })

  it('is told in its words as a text when it has no HTML to draw, or more than the node’s limit', () => {
    expect(partsOf([{ type: 'mock', title: 'T', html: '  \n', fallback: 'Words.' }])).toEqual([{ kind: 'text', title: 'T', text: 'Words.' }])
    expect(partsOf([{ type: 'mock', title: 'T', fallback: 'Words.' }])).toEqual([{ kind: 'text', title: 'T', text: 'Words.' }])
    expect(partsOf([{ type: 'mock', title: 'T', html: 7, fallback: 'Words.' }])).toEqual([{ kind: 'text', title: 'T', text: 'Words.' }])
    expect(partsOf([{ type: 'mock', title: 'T', html: 'x'.repeat(MOCK_HTML_LIMIT + 1), fallback: 'Words.' }])).toEqual([{ kind: 'text', title: 'T', text: 'Words.' }])
    expect(partsOf([{ type: 'mock', title: 'T', html: 'x'.repeat(MOCK_HTML_LIMIT), fallback: 'Words.' }])?.[0]?.kind).toBe('mock')
  })

  it('is left out when it has no words, and never takes the other parts with it', () => {
    const parts = partsOf([{ type: 'mock', title: 'T', html: '<p>x</p>' }, { type: 'mock', html: '<p>x</p>', fallback: '  ' }, { type: 'source', text: 'Where it is from.' }])
    expect(parts).toEqual([{ kind: 'source', text: 'Where it is from.' }])
  })

  it('is drawn across the whole width', () => {
    const parts = partsOf([{ type: 'mock', title: 'T', html: '<p>x</p>', fallback: 'Words.' }, { type: 'checklist', items: [{ text: 'a', done: true }] }]) ?? []
    expect(wideFlagsOf(parts)[0]).toBe(true)
  })
})
