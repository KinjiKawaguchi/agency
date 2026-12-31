import { expectedWords, matchWords } from './words'
import { base, draft, lines } from './example.testdata'

it('agrees with the node on every line including a change in participant names', () => {
  expect(expectedWords(base, draft)).toEqual(lines)
  expect(matchWords(base, draft, lines)).toBe(true)
  expect(draft.rows[4]?.ja).toContain('runner')
  expect(draft.rows[4]?.en).toContain('runner')
})

it('requires each exact line once, in order, with the correct values and no other fields', () => {
  for (const other of [
    [], lines.slice(1), lines.toReversed(), [...lines, lines[0]!], [...lines, 'people[lead]: remove {}'],
    lines.map((line) => line.replace('"art"', '"ops"')),
    lines.map((line) => line.replace('"Draw"', '"Draw","brief":"more"')),
    lines.map((line) => line.replace('unit:', 'units:')),
  ]) expect(matchWords(base, draft, other)).toBe(false)
})

it('does not approve an edit that this sheet cannot describe', () => {
  const others = draft.rows.map((row) => ({ ...row, change: { ...row.change, kind: 'unknownEdit' } })) as unknown as typeof draft.rows
  expect(matchWords(base, { ...draft, rows: others }, lines)).toBe(false)
})

it('never treats an edit to an object as covering every field of that object', () => {
  const extra = { ...draft, definition: { ...draft.definition, label: 'Extra' } }
  expect(matchWords(base, extra, lines)).toBe(false)
  expect(matchWords(base, { ...draft, rows: draft.rows.slice(1) }, lines)).toBe(false)
  const missingName = draft.rows.map((row) => ({ ...row, ja: row.ja.replace('runner', '') }))
  expect(matchWords(base, { ...draft, rows: missingName }, lines)).toBe(false)
  const hidden = { ...draft.definition, agents: draft.definition.agents?.map((one) => ({ ...one, brief: 'more' })) }
  expect(matchWords(base, { ...draft, definition: hidden }, lines)).toBe(false)
})
