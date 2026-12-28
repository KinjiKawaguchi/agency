import { en } from '.'

// The English screens say Task, Project and Sub-task (docs/glossary.md); `ticket`, `epic` and `child` are the API's and the code's names, which keys keep.
// Only the words a screen shows are read here: the values of the catalog, and the text of a value that is a function, without its keys,
// its parameters and the expressions inside `${...}`.
const BANNED = /\b(ticket|epic|child|children)s?\b/i

const LITERAL = /'((?:[^'\\]|\\.)*)'|"((?:[^"\\]|\\.)*)"|`((?:[^`\\]|\\.)*)`/g

const textOfFunction = (source: string): string[] =>
  [...source.matchAll(LITERAL)].map((match) => (match[1] ?? match[2] ?? match[3] ?? '').replace(/\$\{[^}]*\}/g, ''))

function shownTexts(value: unknown, path: string): Array<[string, string]> {
  if (typeof value === 'string') return [[path, value]]
  if (typeof value === 'function') return textOfFunction(value.toString()).map((text): [string, string] => [path, text])
  if (value !== null && typeof value === 'object') {
    return Object.entries(value).flatMap(([key, inner]) => shownTexts(inner, `${path}.${key}`))
  }
  return []
}

describe('the English words of the screens', () => {
  it('say Task, Project and Sub-task, and never ticket, epic or child', () => {
    const found = shownTexts(en, 'en').filter(([, text]) => BANNED.test(text))
    expect(found.map(([path, text]) => `${path}: ${text}`)).toEqual([])
  })

  it('are read in full: the walk reaches the text of a value that is a function', () => {
    const texts = shownTexts(en, 'en').map(([path]) => path)
    expect(texts).toContain('en.tickets.set.notSent')
    expect(texts).toContain('en.people.epicBar')
  })
})
