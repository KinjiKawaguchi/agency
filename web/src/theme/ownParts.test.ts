import { readdirSync, readFileSync } from 'node:fs'
import { join } from 'node:path'

// The screens that are built of the common parts (shared/ui) alone: a text size and a colour of their own have no place in them. A folder is added when its screen has moved.
const FOLDERS = ['pages/settings', 'pages/org-pages', 'widgets/page-rows', 'pages/org-chart/ui/tabs/budget', 'pages/org-chart/ui/tabs/goal', 'pages/org-chart/ui/tabs/tasks']
// The folders whose text sizes are all the theme's, though a colour of their own may still stand in them.
const SIZED = [...FOLDERS, 'pages/inbox', 'pages/latency', 'widgets', 'features/conversation', 'entities/explanation', 'entities/timeline', 'pages/org-chart', 'entities/person', 'entities/participant']
// The drawn pictures show a screen made small, so some of their words are smaller than any on a page. No other size is added.
const IN_PICTURES = [
  'pages/settings/ui/look/confirmPicture.css: 10px',
  'pages/settings/ui/look/confirmPicture.css: 11px',
  'pages/settings/ui/signers/approvingPicture.css: 10px',
  'pages/settings/ui/signers/approvingPicture.css: 11px',
  'pages/settings/ui/signers/approvingPicture.css: 12.5px',
  'pages/settings/ui/signers/approvingPicture.css: 15px',
]

// The initials in a face go with the size of the face, and not with the words beside it. The faces of a folded team in the tree are the smallest.
const IN_FACES = [
  ...['person/ui/face.css', 'participant/ui/participant.css'].flatMap((file) => ['9px', '11px', '13px', '15px'].map((size) => `entities/${file}: ${size}`)),
  'pages/org-chart/ui/units.css: 8px',
]

const CONTROL = /<(?:button|input|select|textarea)\b/g
const TEXT_SIZE = /\bfont(?:-size)?:[^;}]*?([\d.]+(?:px|r?em|pt))/g
// A size written where the part is drawn: a class in brackets, or a style.
const TEXT_SIZE_DRAWN = /\btext-\[[\d.]+[a-z]+\]|\bfontSize\b/g
const COLOUR = /#[0-9a-f]{3,8}\b|\b(?:rgba?|hsla?|oklch|oklab)\(/gi

const files = (end: RegExp, folders = FOLDERS) =>
  folders.flatMap((folder) =>
    readdirSync(join(process.cwd(), 'src', folder), { recursive: true, encoding: 'utf8' })
      .filter((file) => end.test(file) && !file.includes('.test.'))
      .map((file) => ({ file: `${folder}/${file}`, text: readFileSync(join(process.cwd(), 'src', folder, file), 'utf8') })),
  )
const found = (end: RegExp, what: RegExp, folders = FOLDERS): string[] => files(end, folders).flatMap(({ file, text }) => [...text.matchAll(what)].map((one) => `${file}: ${one[1] ?? one[0]}`))

describe('the screens built of the common parts', () => {
  it('have no text size of their own, but in the drawn pictures and in the faces', () => {
    expect([...new Set(found(/\.css$/, TEXT_SIZE, SIZED))].sort()).toEqual([...IN_PICTURES, ...IN_FACES].sort())
  })

  it('have no text size where a part is drawn', () => {
    expect(found(/\.tsx$/, TEXT_SIZE_DRAWN, SIZED)).toEqual([])
    expect('text-[15px] text-sm fontSize: 15'.match(TEXT_SIZE_DRAWN)).toEqual(['text-[15px]', 'fontSize'])
  })

  it('have no colour of their own', () => {
    expect(found(/\.css$/, COLOUR)).toEqual([])
  })
})

describe('the whole client', () => {
  // The common parts draw the controls. The node of the tests (mock, test), the tests and the stories are not the client.
  const DRAWS_CONTROLS = 'shared/ui/'
  const drawn = readdirSync(join(process.cwd(), 'src'), { recursive: true, encoding: 'utf8' }).filter((file) => file.endsWith('.tsx') && !/^(?:mock|test)\/|\.(?:test|stories)\./.test(file))
  const controls = drawn.flatMap((file) => [...readFileSync(join(process.cwd(), 'src', file), 'utf8').matchAll(CONTROL)].map(([control]) => `${file}: ${control}`))

  it('draws a button and a field nowhere but in the common parts', () => {
    expect(drawn.length).toBeGreaterThan(300)
    expect(controls.some((one) => one.startsWith(DRAWS_CONTROLS))).toBe(true)
    expect(controls.filter((one) => !one.startsWith(DRAWS_CONTROLS))).toEqual([])
  })

  const sources = readdirSync(join(process.cwd(), 'src'), { recursive: true, encoding: 'utf8' }).filter((file) => /\.(tsx|css)$/.test(file) && !file.includes('.test.'))
  // The class of the buttons there were before the common one (shared/ui/button.tsx, and plain-button.tsx for the first script).
  const OLD_BUTTON = /(?<![\w-])btn(?![\w-])/

  it('has no button of the old style', () => {
    expect(sources.length).toBeGreaterThan(300)
    expect(sources.filter((file) => OLD_BUTTON.test(readFileSync(join(process.cwd(), 'src', file), 'utf8')))).toEqual([])
    expect(['<button className="btn primary">', '.sheet .btn { }', 'className="my-btn"'].map((text) => OLD_BUTTON.test(text))).toEqual([true, true, false])
  })
})
