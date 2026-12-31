import { describe, expect, it } from 'vitest'
import type { OrgDefinition } from '@/api/clientApi'
import { draftOrg, undoChange, type OrgChange } from './index'

const at = '2026-12-26T12:00:00Z'
const agent = {
  id: 'lead', label: 'Lead', unit: 'app', brief: 'Read the design.\nCheck the result.',
  runsOn: { product: 'sample', model: 'example', effort: 'high' },
}
const definition: OrgDefinition = {
  org: 'acme', label: 'Acme', version: 4, prev: 'earlier', shape: 2, at,
  root: { account: 'root', publicKey: 'sample' },
  units: [{ id: 'app', label: 'App', head: 'lead' }],
  agents: [{ ...agent, job: 'Design' }, { id: 'builder', label: 'Builder' }],
  people: [], departments: [], teams: [], revoked: [],
}
const base = { definition, digest: 'previous' }
const update = (job?: string, id = 'lead'): OrgChange => ({ kind: 'setAgentJob', id, job })

describe('what an agent looks after in an organization draft', () => {
  it('changes only the job and names the old and new values without quoting instructions', () => {
    const edit = { ...update('Review'), brief: 'Ignored', runsOn: { product: 'other' } }
    const before = structuredClone({ base, edit })
    const draft = draftOrg(base, [edit], at)
    expect({ base, edit }).toEqual(before)
    expect(draft.definition).toEqual({
      ...definition, version: 5, prev: 'previous',
      agents: [{ ...agent, job: 'Review' }, definition.agents?.[1]],
    })
    expect(draft.rows[0]).toMatchObject({ mark: 'changed', needsHardware: false })
    for (const text of [draft.rows[0]?.en, draft.rows[0]?.ja]) {
      expect(text).toContain('Lead (lead)')
      expect(text).toContain('Design')
      expect(text).toContain('Review')
      expect(text).not.toContain('Read the design')
    }
  })

  it('omits the field when cleared and leaves unrelated changes in the same draft on undo', () => {
    const edits = [update(), update('Build', 'builder')]
    const draft = draftOrg(base, edits, at)
    expect(draft.definition.agents?.[0]).toStrictEqual(agent)
    expect(draft.definition.agents?.[1]?.job).toBe('Build')
    expect(draft.rows[0]?.needsHardware).toBe(false)
    expect(undoChange(base, edits, 0)).toEqual({ ok: true, changes: edits.slice(1) })
  })

  it('accepts 80 Unicode characters and refuses malformed jobs or unknown agents', () => {
    const job = '🌿'.repeat(80)
    expect(draftOrg(base, [update(job)], at).definition.agents?.[0]?.job).toBe(job)
    for (const value of ['', ' ', job + 'x', 'two\nlines', 'hidden\u202e', '\ud800']) {
      expect(() => draftOrg(base, [update(value)], at)).toThrow()
    }
    expect(() => draftOrg(base, [update('Test', 'app')], at)).toThrow()
  })
})
