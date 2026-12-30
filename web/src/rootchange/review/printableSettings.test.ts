import type { OrgDefinition } from '@/api/clientApi'
import { row } from '../draft/rows'
import type { OrgChange } from '../draft'
import { base } from './example.testdata'
import { describedSetting } from './settings'
import { expectedWords, matchWords } from './words'

const org: OrgDefinition = {
  ...base.definition,
  units: [
    { id: 'apps', label: 'Apps', team: { node: 'https://old\u202e.example' } },
    { id: 'ops', label: 'Ops', team: { node: 'https://new\u200b.example' } },
  ],
  agents: [{ id: 'bot', label: 'Bot', job: 'Old\u2066', unit: 'ops' }],
}

const changes: OrgChange[] = [
  { kind: 'renameTeam', id: 'apps', label: 'Mobile\u202e' },
  { kind: 'setTeamNode', id: 'apps', node: 'https://new\u200b.example' },
  { kind: 'setAgentJob', id: 'bot', job: 'Review\u200b' },
]

it.each(changes)('marks invisible characters in both descriptions of $kind without rewriting the definition', change => {
  const detail = row(org, change, false, [])
  for (const locale of ['ja', 'en'] as const) {
    expect(detail[locale]).toContain('?')
    expect(detail[locale]).not.toMatch(/[\u202e\u200b\u2066]/)
  }
  const next = describedSetting(org, org, detail)!
  expect(JSON.stringify(next)).toContain('node' in change ? change.node : 'label' in change ? change.label : 'Review\u200b')
  const before = { ...base, definition: org }
  const definition = { ...next, prev: base.digest, version: org.version + 1 }
  const draft = { rows: [detail], definition }
  const words = expectedWords(before, draft)
  expect(words.join('')).not.toMatch(/[\u202e\u200b\u2066]/)
  for (const locale of ['ja', 'en'] as const) {
    const exposed = { ...detail, [locale]: detail[locale].replace('?', '\u202e') }
    expect(matchWords(before, { ...draft, rows: [exposed] }, words)).toBe(false)
  }
})

it('also marks the job when adding an agent', () => {
  const detail = row(org, { kind: 'addAgent', id: 'new', label: 'New', unit: 'ops', job: 'Rev\u200biew' }, false, [])
  expect(detail.en).toContain('Rev?iew')
  expect(detail.ja).toContain('Rev?iew')
})
