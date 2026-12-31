import { readdirSync, readFileSync } from 'node:fs'
import { join } from 'node:path'

// Three corners (agency#1538, agency#5879): fully round for what is pressed or typed on one line, 20 px for what holds more, 16 px for a row of a list.
const SOURCE = join(process.cwd(), 'src')
const source = (file: string): string => readFileSync(join(SOURCE, file), 'utf8')
const stylesheets = readdirSync(SOURCE, { recursive: true, encoding: 'utf8' }).filter((file) => file.endsWith('.css'))

function radiusOf(file: string, selector: string): string | undefined {
  const escaped = selector.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')
  const rule = source(file).match(new RegExp(`(?:^|\\n)\\s*${escaped}\\s*\\{([^}]*)\\}`))
  return rule?.[1]!.match(/border-radius:\s*([^;]+);/)?.[1]?.trim()
}

describe('corners', () => {
  it('has exactly the three corner tokens', () => {
    const tokens = [...source('theme/tokens.css').matchAll(/(--radius[\w-]*):\s*([^;]+);/g)].map((match) => [match[1], match[2]])
    expect(tokens).toEqual([
      ['--radius-control', '999px'],
      ['--radius-panel', '20px'],
      ['--radius-row', '16px'],
    ])
  })

  it('names one of the three tokens wherever a stylesheet uses a radius token', () => {
    const others = stylesheets.flatMap((file) =>
      [...source(file).matchAll(/var\((--radius[\w-]*)/g)]
        .map((match) => match[1])
        .filter((name) => name !== '--radius-control' && name !== '--radius-panel' && name !== '--radius-row')
        .map((name) => `${file}: ${name}`),
    )
    expect(others).toEqual([])
  })

  it.each([
    ['theme/base.css', '.btn', 'control'],
    ['pages/inbox/ui/list/list.css', '.inbox-achip', 'control'],
    ['pages/inbox/ui/frame.css', '.inbox-search-shape', 'control'],
    ['shared/ui/write-box.css', "[data-slot='write-box']", 'panel'],
    ['pages/inbox/ui/request/item.css', ".inbox-note[data-slot='textarea']", 'panel'],
    ['device/device.css', '.device-card', 'panel'],
    ['features/recovery/ui/recovery.css', '.recovery-notice', 'panel'],
    ['pages/inbox/ui/inbox.css', '.inbox-card', 'row'],
  ] as const)('%s %s has the %s corner', (file, selector, token) => {
    expect(radiusOf(file, selector)).toBe(`var(--radius-${token})`)
  })

  it('rounds the top of the sheet that rises on a phone, and all of it where it floats', () => {
    const sheet = source('shared/sheet/sheet.css')
    expect(sheet).toContain('border-radius: var(--radius-panel) var(--radius-panel) 0 0;')
    expect(sheet).toMatch(/\.inbox-sheet\s*\{[^}]*border-radius: var\(--radius-panel\);/)
  })
})
