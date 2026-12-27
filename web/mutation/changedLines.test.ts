import { addedRanges, isMutated, select } from './changedLines'

const diff = (file: string, ...hunks: string[]): string => `diff --git a/${file} b/${file}\n--- a/${file}\n+++ b/${file}\n${hunks.join('\n')}\n`

describe('the lines a pull request changes in the client', () => {
  it('reads the added lines of each hunk, a hunk of one line with no count as one', () => {
    const text = diff('src/talk/a.ts', '@@ -3,2 +3,4 @@ context', '+x', '@@ -20 +22 @@', '+y', '@@ -30,0 +33,2 @@', '+z')
    expect(addedRanges(text)).toEqual([
      { file: 'src/talk/a.ts', from: 3, to: 6 },
      { file: 'src/talk/a.ts', from: 22, to: 22 },
      { file: 'src/talk/a.ts', from: 33, to: 34 },
    ])
  })

  it('adds nothing for a hunk that only deletes lines', () => {
    expect(addedRanges(diff('src/talk/a.ts', '@@ -5,3 +4,0 @@', '-gone'))).toEqual([])
  })

  it('keeps each file’s lines with its own file, and a deleted file has none', () => {
    const text = diff('src/a.ts', '@@ -1 +1 @@') + diff('src/b.tsx', '@@ -9 +9,2 @@') + 'diff --git a/src/c.ts b/src/c.ts\n--- a/src/c.ts\n+++ /dev/null\n@@ -1,4 +0,0 @@\n'
    expect(addedRanges(text).map((range) => `${range.file}:${range.from}-${range.to}`)).toEqual(['src/a.ts:1-1', 'src/b.tsx:9-10'])
  })

  it('reads hunks whose line numbers and counts have several digits', () => {
    expect(addedRanges(diff('src/a.ts', '@@ -120,35 +141,28 @@')).map((range) => `${range.from}-${range.to}`)).toEqual(['141-168'])
  })

  it('reads the lines of a file only after its own header, never those after a deleted file’s', () => {
    const deleted = 'diff --git a/src/c.ts b/src/c.ts\n--- a/src/c.ts\n+++ /dev/null\n@@ -1,4 +1,2 @@\n'
    expect(addedRanges(deleted)).toEqual([])
    expect(addedRanges('@@ -1 +1 @@\n')).toEqual([])
    expect(addedRanges(`+++ b/src/a.ts\n@@ -1 +1 @@\n${deleted}`)).toEqual([{ file: 'src/a.ts', from: 1, to: 1 }])
  })

  it('takes a file header only at the start of a line', () => {
    expect(addedRanges('+++ a +++ b/src/a.ts\n@@ -1 +1 @@\n')).toEqual([])
  })

  it('takes a hunk header only at the start of a line', () => {
    expect(addedRanges(diff('src/a.ts', '+ text @@ -1 +1 @@'))).toEqual([])
  })

  it('mutates the client’s sources, and not its tests, helpers, declarations, words or other files', () => {
    expect(isMutated('src/talk/voice/settings.ts')).toBe(true)
    expect(isMutated('src/pages/settings/ui/rows/voice.tsx')).toBe(true)
    // Each rule names a place or an ending: a path that only contains one is a source.
    for (const file of ['src/talk/src/test/a.ts', 'src/talk/src/i18n/a.ts', 'src/a.test.ts.ts', 'src/a.d.ts.ts', 'src/a.tsx.ts']) {
      expect(isMutated(file), file).toBe(true)
    }
    for (const file of ['web/src/a.ts', 'src/a.ts.map', 'src/a.tsc']) expect(isMutated(file), file).toBe(false)
    for (const file of ['src/talk/Composer.test.tsx', 'src/talk/voice/settings.test.ts', 'src/test/setup.ts', 'src/vite-env.d.ts', 'src/i18n/en/talk.ts', 'src/talk/talk.css', 'e2e/talk.spec.ts', 'scripts/check-budget.ts', 'src/a.d.ts']) {
      expect(isMutated(file), file).toBe(false)
    }
    expect(addedRanges(diff('src/talk/Composer.test.tsx', '@@ -1 +1 @@'))).toEqual([])
  })
})

describe('the run’s limit on lines', () => {
  const ranges = [
    { file: 'src/a.ts', from: 1, to: 10 },
    { file: 'src/b.ts', from: 5, to: 9 },
  ]

  it('takes every range when they fit, and a range of one line as `file:n-n`', () => {
    expect(select(ranges, 15)).toEqual({ mutate: ['src/a.ts:1-10', 'src/b.ts:5-9'], lines: 15, leftOut: 0 })
    expect(select([{ file: 'src/a.ts', from: 7, to: 7 }], 1)).toEqual({ mutate: ['src/a.ts:7-7'], lines: 1, leftOut: 0 })
  })

  it('cuts the range that does not fit and counts every line it left out', () => {
    expect(select(ranges, 12)).toEqual({ mutate: ['src/a.ts:1-10', 'src/b.ts:5-6'], lines: 12, leftOut: 3 })
    expect(select(ranges, 10)).toEqual({ mutate: ['src/a.ts:1-10'], lines: 10, leftOut: 5 })
  })
})
