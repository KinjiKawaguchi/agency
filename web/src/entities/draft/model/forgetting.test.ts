import * as drafts from '..'

// The drafts that the store did not take are all there is of them, so nothing but the tests' setup may have them forgotten.

const SOURCES = import.meta.glob<string>('/src/**/*.{ts,tsx}', { query: '?raw', import: 'default', eager: true })

it('is not offered by the folder of the drafts', () => {
  expect(Object.keys(drafts)).toContain('keptDrafts')
  expect(Object.keys(drafts)).not.toContain('forgetAsOnANewPage')
})

it('is named by no file but its own and the setup of the tests', () => {
  const naming = Object.entries(SOURCES).filter(([path, source]) => !/\.test\.tsx?$/.test(path) && source.includes('forgetAsOnANewPage'))
  expect(naming.map(([path]) => path).sort()).toEqual(['/src/entities/draft/model/keptDrafts.ts', '/src/test/setup.ts'])
})
