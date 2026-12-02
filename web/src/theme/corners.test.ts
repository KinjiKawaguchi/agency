import { readdirSync, readFileSync } from 'node:fs'
import { join } from 'node:path'

// Two corners (agency#1538): fully round for what is pressed or typed on one line, 20 px for what holds more.
const SOURCE = join(process.cwd(), 'src')
const source = (file: string): string => readFileSync(join(SOURCE, file), 'utf8')
const stylesheets = readdirSync(SOURCE, { recursive: true, encoding: 'utf8' }).filter((file) => file.endsWith('.css'))

function radiusOf(file: string, selector: string): string | undefined {
  const escaped = selector.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')
  const rule = source(file).match(new RegExp(`(?:^|\\n)\\s*${escaped}\\s*\\{([^}]*)\\}`))
  return rule?.[1]!.match(/border-radius:\s*([^;]+);/)?.[1]?.trim()
}

describe('corners', () => {
  it('has exactly the two corner tokens', () => {
    const tokens = [...source('theme/tokens.css').matchAll(/(--radius[\w-]*):\s*([^;]+);/g)].map((match) => [match[1], match[2]])
    expect(tokens).toEqual([
      ['--radius-control', '999px'],
      ['--radius-panel', '20px'],
    ])
  })

  it('names one of the two tokens wherever a stylesheet uses a radius token', () => {
    const others = stylesheets.flatMap((file) =>
      [...source(file).matchAll(/var\((--radius[\w-]*)/g)]
        .map((match) => match[1])
        .filter((name) => name !== '--radius-control' && name !== '--radius-panel')
        .map((name) => `${file}: ${name}`),
    )
    expect(others).toEqual([])
  })

  it.each([
    ['theme/base.css', '.btn', 'control'],
    ['desk/inbox/inbox.css', '.inbox-achip', 'control'],
    ['desk/inbox/inbox.css', '.inbox-search input', 'control'],
    ['units/units.css', '.unit-tag', 'control'],
    ['talk/talk.css', '.talk-field', 'panel'],
    ['desk/inbox/item.css', '.inbox-note', 'panel'],
    ['device/device.css', '.device-card', 'panel'],
    ['recovery/recovery.css', '.recovery-notice', 'panel'],
  ] as const)('%s %s has the %s corner', (file, selector, token) => {
    expect(radiusOf(file, selector)).toBe(`var(--radius-${token})`)
  })

  it('rounds the top of the sheet that rises on a phone, and all of it where it floats', () => {
    const sheet = source('desk/inbox/layout.css')
    expect(sheet).toContain('border-radius: var(--radius-panel) var(--radius-panel) 0 0;')
    expect(sheet).toMatch(/\.inbox-sheet\s*\{[^}]*border-radius: var\(--radius-panel\);/)
  })
})
