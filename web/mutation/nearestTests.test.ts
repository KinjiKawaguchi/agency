import { importersOf, isTestFile, testsFor, type Sources } from './nearestTests'

const sources: Sources = {
  'src/shared/Gauge.tsx': "import './gauge.css'\nexport const Gauge = () => null",
  'src/shared/gauge.css': '',
  'src/shared/Gauge.test.tsx': "import { Gauge } from './Gauge'",
  'src/costs/CostsView.tsx': "import { Gauge } from '../shared/Gauge'",
  'src/costs/CostsView.test.tsx': "import { CostsView } from './CostsView'",
  'src/app/App.tsx': "import { CostsView } from '../costs/CostsView'\nimport { Shell } from './shell'",
  'src/app/shell/index.ts': 'export const Shell = 1',
  'src/test/render.tsx': "import { App } from '../app/App'",
  'src/desk/Desk.test.tsx': "import { renderApp } from '../test/render'",
  'src/desk/Part.tsx': 'export const Part = 1',
  'src/desk/Row.tsx': "import { Part } from './Part'",
  'src/desk/Row.test.tsx': "import { Row } from './Row'",
  'src/lonely/Alone.tsx': 'export const Alone = 1',
  'src/lonely/Other.tsx': "import { Alone } from './Alone'",
}

describe('the tests that stand nearest to a changed file', () => {
  it('takes the tests that import the file itself and no farther ones', () => {
    expect(testsFor(['src/shared/Gauge.tsx'], sources)).toEqual({ testFiles: ['src/shared/Gauge.test.tsx'], untested: [] })
  })

  it('follows an import that names its file from `src/`', () => {
    const aliased = { ...sources, 'src/shared/Gauge.test.tsx': 'import { Gauge } from "@/shared/Gauge"' }
    expect(testsFor(['src/shared/Gauge.tsx'], aliased).testFiles).toEqual(['src/shared/Gauge.test.tsx'])
  })

  it('goes outward one importer at a time when no test imports the file, and stops at the first distance that holds a test', () => {
    expect(testsFor(['src/desk/Part.tsx'], sources).testFiles).toEqual(['src/desk/Row.test.tsx'])
    const farther = { ...sources, 'src/desk/Row.test.tsx': 'nothing', 'src/desk/Page.tsx': "import { Row } from './Row'", 'src/desk/Page.test.tsx': "import { Page } from './Page'" }
    expect(testsFor(['src/desk/Part.tsx'], farther).testFiles).toEqual(['src/desk/Page.test.tsx'])
  })

  it('never walks through a test helper, which is how every test of the app reaches every file', () => {
    const choice = testsFor(['src/app/App.tsx'], sources)
    expect(choice.testFiles).toEqual([])
    expect(choice.untested).toEqual(['src/app/App.tsx'])
  })

  it('names a file that no test reaches, and keeps the tests of the others', () => {
    const choice = testsFor(['src/lonely/Alone.tsx', 'src/shared/Gauge.tsx'], sources)
    expect(choice.testFiles).toEqual(['src/shared/Gauge.test.tsx'])
    expect(choice.untested).toEqual(['src/lonely/Alone.tsx'])
  })

  it('lists each test once, sorted, whatever the order and the repeats of the changed files', () => {
    const choice = testsFor(['src/costs/CostsView.tsx', 'src/shared/Gauge.tsx', 'src/costs/CostsView.tsx'], sources)
    expect(choice.testFiles).toEqual(['src/costs/CostsView.test.tsx', 'src/shared/Gauge.test.tsx'])
  })

  it('reaches a file through an index and a file written without its extension', () => {
    expect(importersOf(sources).get('src/app/shell/index.ts')).toEqual(['src/app/App.tsx'])
    expect([...(importersOf(sources).get('src/costs/CostsView.tsx') ?? [])].sort()).toEqual(['src/app/App.tsx', 'src/costs/CostsView.test.tsx'])
  })

  it('reads a relative import that goes up, and a dynamic import, and none that names a package', () => {
    const more: Sources = {
      'src/a/deep/x.ts': '',
      'src/a/up.test.ts': "import { x } from './deep/x'\nconst later = import('./deep/x')\nimport { y } from 'react'\nimport { z } from '../../node_modules/q'",
      'src/b/back.test.ts': "import { x } from '../a/deep/x'",
    }
    expect(importersOf(more).get('src/a/deep/x.ts')).toEqual(['src/a/up.test.ts', 'src/a/up.test.ts', 'src/b/back.test.ts'])
    expect(testsFor(['src/a/deep/x.ts'], more).testFiles).toEqual(['src/a/up.test.ts', 'src/b/back.test.ts'])
  })

  it('counts a test written in the helpers folder as a test, and a file of it that is no test as a helper', () => {
    expect(isTestFile('src/test/failedAttempt.test.ts')).toBe(true)
    expect(isTestFile('src/test/render.tsx')).toBe(false)
    const withTest: Sources = { 'src/a.ts': '', 'src/test/a.test.ts': "import './../a'" }
    expect(testsFor(['src/a.ts'], withTest).testFiles).toEqual(['src/test/a.test.ts'])
  })
})
