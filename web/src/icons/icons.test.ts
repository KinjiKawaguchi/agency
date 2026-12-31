// @vitest-environment jsdom
import { readdirSync, readFileSync, statSync } from 'node:fs'
import { join, relative } from 'node:path'
import { ja } from '../i18n/ja'
import { outsideTheRules } from '../test/drawingRules'
import { en } from '../i18n/en'
import frameDrawings from '../../../design/icons/icons.svg?frame'
import iconFile from '../../../design/icons/icons.svg?raw'
import { drawings as pageDrawings } from './pageDrawings'
import { drawingOf, drawnIds, FRAME_ICONS, iconId, ICON_NAMES, idOf, NOT_ADOPTED, partsOf, spriteOf, STATE_KINDS, stateId, symbolsOf } from './registry'

// The file of the icons (design/icons/icons.svg) is the one source of every client's icons. It is markup that the web puts in the page, so it is held to what a drawing may be: no script, no style, no
// address, no foreign content; and every symbol in it is either adopted, a state mark, or named as not adopted, so that one that is added is looked at.
const symbols = symbolsOf(iconFile)
const documentOf = (symbol: string): Element => new DOMParser().parseFromString(`<svg xmlns="http://www.w3.org/2000/svg">${symbol}</svg>`, 'image/svg+xml').documentElement

describe('the file of the icons', () => {
  it('holds every adopted icon, the three state marks and the four that are not adopted, and nothing else', () => {
    const ids = symbols.map((symbol) => idOf(symbol)).sort()
    expect(ids).toEqual([...ICON_NAMES.map(iconId), ...NOT_ADOPTED.map((name) => `i-${name}`), ...STATE_KINDS.map(stateId)].sort())
    expect(new Set(ids).size).toBe(ids.length)
  })

  it('draws each symbol on the 24 grid with a word and a meaning', () => {
    for (const symbol of symbols) {
      const element = documentOf(symbol).querySelector('symbol') as Element
      expect(element.getAttribute('viewBox'), idOf(symbol)).toBe('0 0 24 24')
      expect(element.querySelector('title')?.textContent?.trim(), idOf(symbol)).toBeTruthy()
      expect(element.querySelector('desc')?.textContent?.trim(), idOf(symbol)).toBeTruthy()
    }
  })

  it('holds a drawing to its own lines: no script, no style, no address, no foreign content, no handler', () => {
    for (const symbol of symbols) {
      const root = documentOf(symbol)
      expect(root.querySelector('parsererror'), idOf(symbol)).toBeNull()
      expect(outsideTheRules(root), idOf(symbol)).toEqual([])
    }
    expect(symbols.join('')).not.toMatch(/<script|<style|<foreignObject|<image|<use\b|xlink:href|\bhref=|\bon[a-z]+=|javascript:/i)
  })

  it('draws an icon in the one way: a line of 1.5 with round ends, in the colour of the text', () => {
    for (const name of [...ICON_NAMES, ...NOT_ADOPTED]) {
      const element = documentOf(symbols.find((symbol) => idOf(symbol) === `i-${name}`) as string).querySelector('symbol') as Element
      expect(element.getAttribute('stroke'), name).toBe('currentColor')
      expect(element.getAttribute('stroke-width'), name).toBe('1.5')
      expect(element.getAttribute('stroke-linecap'), name).toBe('round')
      expect(element.getAttribute('stroke-linejoin'), name).toBe('round')
    }
  })

  it('is the source of the words of the icons: the title of each symbol is the Japanese word of the catalog', () => {
    const titleOf = (id: string): string => documentOf(symbols.find((symbol) => idOf(symbol) === id) as string).querySelector('title')?.textContent?.trim() ?? ''
    for (const name of ICON_NAMES) expect(ja.icons.words[name], name).toBe(titleOf(iconId(name)))
    for (const kind of STATE_KINDS) expect(ja.icons.states[kind], kind).toBe(titleOf(stateId(kind)))
  })

  it('has an English word for every icon and every state, and one word for one meaning', () => {
    for (const name of ICON_NAMES) expect(en.icons.words[name].trim(), name).not.toBe('')
    const words = Object.values(en.icons.words)
    expect(new Set(words).size).toBe(words.length)
    expect(new Set(Object.values(ja.icons.words)).size).toBe(Object.values(ja.icons.words).length)
  })
})

describe('the sprite', () => {
  it('has the drawings of the symbols that are drawn, as they are written, and none that is not adopted', () => {
    const sprite = spriteOf(iconFile)
    expect(symbolsOf(sprite).map((symbol) => idOf(symbol)).sort()).toEqual([...drawnIds()].sort())
    for (const name of NOT_ADOPTED) expect(sprite).not.toContain(`id="i-${name}"`)
    for (const symbol of symbolsOf(sprite)) expect(symbols.map(drawingOf)).toContain(symbol)
  })

  it('is what the build keeps of the file: the sprite of the file again is the same, so the plugin and the runtime agree', () => {
    expect(spriteOf(spriteOf(iconFile))).toBe(spriteOf(iconFile))
  })

  it('says no word of its own: the words of the page are the catalog’s, in the viewer’s language, and the design’s hover words and meanings stay in the file', () => {
    const sprite = spriteOf(iconFile)
    expect(sprite).not.toMatch(/<title|<desc/)
    for (const name of ICON_NAMES) expect(sprite).not.toContain(ja.icons.words[name])
    expect(iconFile).toContain('<title>検索</title>')
  })

  it('is of the file it is given, and has nothing for a text that holds no symbol', () => {
    expect(spriteOf('<svg><g/></svg>')).toBe('')
    expect(symbolsOf(spriteOf(`<svg>${symbols.find((symbol) => idOf(symbol) === 'i-filter')}</svg>`))).toHaveLength(1)
  })
})

describe('the two parts of the sprite', () => {
  it('hold every drawing once: the first script the icons of the frame, and the file of the pages the others with the state marks', () => {
    const { frame, pages } = partsOf(spriteOf(iconFile))
    const idsOf = (part: string) => symbolsOf(part).map((symbol) => idOf(symbol)).sort()
    expect(idsOf(frame)).toEqual(FRAME_ICONS.map(iconId).sort())
    expect([...idsOf(frame), ...idsOf(pages)].sort()).toEqual([...drawnIds()].sort())
  })

  it('are what the build gives for the two addresses', () => {
    expect({ frame: frameDrawings, pages: pageDrawings }).toEqual(partsOf(spriteOf(iconFile)))
  })
})

// What no screen does with its own hands: draw an icon of its own, put a bare icon in a button, or use an icon that is not adopted.
const SRC = join(process.cwd(), 'src')
const sources = (dir: string): string[] =>
  readdirSync(dir).flatMap((name) => {
    const path = join(dir, name)
    if (statSync(path).isDirectory()) return sources(path)
    return /\.tsx$/.test(name) && !/\.test\.tsx$/.test(name) ? [path] : []
  })
const code = sources(SRC).map((file) => ({ file: relative(SRC, file), text: readFileSync(file, 'utf8') }))

describe('the screens of the client', () => {
  it('never put a bare icon in a button: an icon-only control is an IconButton, which carries the word', () => {
    const bare = code.filter(({ file, text }) => !file.startsWith('icons/') && /<button\b[^>]*>\s*<(Icon|svg)\b/.test(text)).map(({ file }) => file)
    expect(bare).toEqual([])
  })

  it('never put a bare icon in a link either: a link that holds only an icon carries the word as its title and its name', () => {
    const bare = code.filter(({ file }) => !file.startsWith('icons/')).flatMap(({ file, text }) => [...text.matchAll(/<(?:Link|a)\b[^>]*>\s*<Icon\b[^>]*\/>\s*<\/(?:Link|a)>/g)].filter((found) => !/title=\{?/.test(found[0]) || !/aria-label=/.test(found[0])).map(() => file))
    expect(bare).toEqual([])
  })

  it('draw no icon of their own: the one inline SVG of a file is a chart, a graph or a picture that is not an icon', () => {
    // A ratchet: the files below draw an SVG of their own today (charts, graphs, an empty state's picture, the priority bars, the board and project views, the states of a task and of a step of a timeline, the ring of how many are done and the branch of the button that shows one unit alone, which the set does not have, the mark of what is wrong, and the spinner, the tick that is drawn and the pointer and the cloud of a moving picture, which move: an icon of the set is one still picture); a new file does not, and one that moves to an icon of the set leaves the list.
    const KNOWN = ['pages/latency/ui/HourTrend.tsx', 'pages/org-chart/ui/tabs/goal/KpiTrend.tsx', 'pages/inbox/ui/list/InboxList.tsx', 'pages/inbox/ui/request/SentCard.tsx', 'pages/inbox/ui/request/AboutWhat.tsx', 'entities/task/ui/icons.tsx', 'shared/ui/alert-mark.tsx', 'shared/ui/spinner.tsx', 'shared/ui/save-button.tsx', 'shared/voice-consent/WhereItGoes.tsx', 'pages/settings/ui/look/ConfirmPicture.tsx', 'pages/settings/ui/notices/HowToAllow.tsx', 'pages/settings/ui/signers/ApprovingPicture.tsx', 'shared/lib/loading/LoadFailed.tsx', 'pages/org-chart/ui/tabs/goal/Spark.tsx', 'entities/timeline/ui/TimelineIcons.tsx', 'shared/ui/progress-ring.tsx', 'pages/org-chart/ui/badges.tsx', 'pages/org-chart/ui/tree/only.tsx', 'pages/org-chart/ui/tabs/tasks/TaskViewWord.tsx']
    const own = code.filter(({ file, text }) => !file.startsWith('icons/') && /<svg\b/.test(text)).map(({ file }) => file)
    expect(own.filter((file) => !KNOWN.includes(file))).toEqual([])
  })

  it('use none of the icons that are not adopted', () => {
    const used = code.filter(({ file, text }) => !file.startsWith('icons/') && new RegExp(`(name|icon)=["'{]+(${NOT_ADOPTED.join('|')})\\b|#i-(${NOT_ADOPTED.join('|')})\\b`).test(text)).map(({ file }) => file)
    expect(used).toEqual([])
  })
})
