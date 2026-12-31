import { readdirSync, readFileSync } from 'node:fs'

// The links of an explanation (agency#2307): the web addresses in its free text are links, and only through `LinkedText`, which makes a link only of what
// `openableUrl` allows; a mock is drawn in its own frame and makes none. A file here that drew an anchor, set an address or read text as Markdown or HTML would make
// links by another rule, so none does.
const FOLDERS = ['src/entities/explanation/model', 'src/entities/explanation/ui', 'src/pages/inbox/ui/request/explanation']
const sources = FOLDERS.flatMap((folder) =>
  readdirSync(folder)
    .filter((name) => /\.tsx?$/.test(name) && !/\.test\.tsx?$/.test(name))
    .map((name) => ({ name, text: readFileSync(`${folder}/${name}`, 'utf8') })),
)

describe('the links of an explanation', () => {
  it('are drawn only through LinkedText: no file of the explanation draws an anchor, sets an address or reads Markdown or HTML of the author’s', () => {
    expect(sources.length).toBeGreaterThan(10)
    for (const { name, text } of sources) {
      expect(text, name).not.toMatch(/<a[\s>]/)
      expect(text, name).not.toMatch(/\bhref\b|dangerouslySetInnerHTML|react-markdown|shared\/ui\/Markdown/)
    }
  })

  it('come from LinkedText in the parts and the background, and not in the mock’s frame', () => {
    const importers = sources.filter(({ text }) => text.includes("from '@/links/LinkedText'")).map(({ name }) => name)
    expect(importers.sort()).toEqual(['ExplanationView.tsx', 'PartViews.tsx'])
    const mock = sources.find(({ name }) => name === 'MockFrame.tsx')?.text
    expect(mock).toContain('sandbox')
    expect(mock).not.toContain('LinkedText')
  })
})
