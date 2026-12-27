import { readdirSync, readFileSync } from 'node:fs'
import { join } from 'node:path'

const SOURCE = join(process.cwd(), 'src')
const source = (file: string): string => readFileSync(join(SOURCE, file), 'utf8')
const stylesheets = readdirSync(SOURCE, { recursive: true, encoding: 'utf8' })
  .filter((file) => file.endsWith('.css'))
  .sort()

const SCALES = {
  space: { '2': '2px', '4': '4px', '8': '8px', '12': '12px', '16': '16px', '24': '24px', '32': '32px', '48': '48px' },
  text: { note: '12px', support: '13px', body: '14px', title: '16px', heading: '20px', figure: '28px' },
  leading: { heading: '1.4', row: '1.5', body: '1.7' },
  weight: { normal: '400', strong: '600', heading: '700' },
  height: { small: '32px', normal: '36px', large: '44px' },
  layer: { header: '5', menu: '20', window: '25', sheet: '30', toast: '50' },
  shadow: { float: '0 8px 28px rgb(0 0 0 / 0.26)' },
  time: { touch: '150ms', change: '250ms', appear: '350ms', tell: '500ms' },
  ease: { move: 'cubic-bezier(0.3, 0, 0.1, 1)' },
}
const NAMES = Object.keys(SCALES).join('|')

/** The widths of a stylesheet's media queries that are none of the two breakpoints, counted from either side of each. The range syntax (`width <= 600px`) is given back whole: a query has one way to be written. */
const oddWidths = (css: string): string[] =>
  [...css.matchAll(/@media[^{]*/g)]
    .flatMap(([query]) => [...query.matchAll(/(min|max)-width:\s*([\d.]+\w+)|[^(]*[<>][^)]*/g)].map(([whole, side, width]) => (side === undefined ? whole : `${side} ${width}`)))
    .filter((width) => !['min 720px', 'max 719px', 'min 1400px', 'max 1399px'].includes(width))

describe('scales', () => {
  it('has these steps and no other', () => {
    const steps = [...source('theme/tokens.css').matchAll(new RegExp(`^\\s*--((?:${NAMES})-[\\w-]+):\\s*([^;]+);`, 'gm'))].map(([, name, value]) => [name, value])
    expect(steps).toEqual(Object.entries(SCALES).flatMap(([scale, own]) => Object.entries(own).map(([step, value]) => [`${scale}-${step}`, value])))
  })

  it('gives the steps their values in tokens.css only', () => {
    const elsewhere = stylesheets
      .filter((file) => file !== 'theme/tokens.css')
      .flatMap((file) => [...source(file).matchAll(new RegExp(`--(?:${NAMES})-[\\w-]+\\s*:`, 'g'))].map(([found]) => `${file}: ${found}`))
    expect(elsewhere).toEqual([])
  })

  it('names a step that exists wherever a stylesheet uses a scale', () => {
    const steps = new Set(Object.entries(SCALES).flatMap(([scale, own]) => Object.keys(own).map((step) => `${scale}-${step}`)))
    const unknown = stylesheets.flatMap((file) =>
      [...source(file).matchAll(new RegExp(`var\\(\\s*--((?:${NAMES})-[\\w-]+)`, 'g'))].filter(([, name]) => !steps.has(name!)).map(([, name]) => `${file}: ${name}`),
    )
    expect(unknown).toEqual([])
  })

  // The screens that have not moved to the scales. A stylesheet leaves the list when it moves, and none is added.
  it('breaks at the two breakpoints, except in the stylesheets that have not moved', () => {
    const odd = stylesheets.flatMap((file) => oddWidths(source(file)).map((width) => `${file}: ${width}`))
    expect(odd).toEqual([
      'claim/claim.css: max 480px',
      'device/device.css: max 720px',
      'device/device.css: max 720px',
      'metrics/metrics.css: max 640px',
      'pages/inbox/ui/item.css: max 720px',
      'theme/tokens.css: max 720px',
      'units/plugins/pluginSheet.css: max 520px',
      'units/plugins/plugins.css: max 620px',
      'units/tabs/budget/budget.css: max 520px',
      'units/tabs/budget/budget.css: max 520px',
      'units/tabs/budget/budgetSheet.css: max 520px',
      'units/tabs/goal/targetSheet.css: max 520px',
      'units/tabs/state/state.css: min 1000px',
    ])
  })
})
