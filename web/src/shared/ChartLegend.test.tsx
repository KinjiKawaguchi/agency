import { render } from '@testing-library/react'
import { readdirSync, readFileSync } from 'node:fs'
import { join } from 'node:path'
import { ChartLegend } from './ChartLegend'

/** Every source file of the app, tests left out. */
function sources(directory: string): { path: string; text: string }[] {
  return readdirSync(directory, { withFileTypes: true }).flatMap((entry) => {
    const path = join(directory, entry.name)
    if (entry.isDirectory()) return sources(path)
    return /\.tsx?$/.test(entry.name) && !/\.test\.tsx?$/.test(entry.name) ? [{ path, text: readFileSync(path, 'utf8') }] : []
  })
}

describe('the legend of a chart', () => {
  it('is a list of its items with the class of its style, and its own class beside it when given', () => {
    const { container } = render(<ChartLegend className="ev-timelegend"><li>One</li></ChartLegend>)
    expect(container.querySelector('ul')?.className).toBe('legend ev-timelegend')
    expect(render(<ChartLegend><li>One</li></ChartLegend>).container.querySelector('ul')?.className).toBe('legend')
  })

  it('brings its own style: the component imports the file that defines it, and no other file defines or draws it, so that a page has it however it is reached', () => {
    const files = sources('src')
    const component = files.find((file) => file.path.endsWith('shared/ChartLegend.tsx'))
    expect(component?.text).toContain("import './legend.css'")
    expect(readFileSync('src/shared/legend.css', 'utf8')).toMatch(/\.legend \{[^}]*list-style: none/)
    for (const file of files.filter((one) => one !== component)) {
      expect(file.text, file.path).not.toMatch(/className="legend\b|className=\{`legend\b/)
    }
    for (const css of ['src/usage/usage.css', 'src/evaluation/evaluation.css', 'src/trends/trends.css']) expect(readFileSync(css, 'utf8'), css).not.toMatch(/^\.legend\b/m)
  })
})
