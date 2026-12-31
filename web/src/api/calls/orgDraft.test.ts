// @vitest-environment jsdom
import vectors from '../../../../testdata/settings-approval.vectors.json' with { type: 'json' }
import { createApiClient } from '../client'
import { draftCalls } from './orgDraft'

function read(fields: Record<string, unknown>) {
  const definition = { ...vectors.definition, ...fields }
  const api = createApiClient(async () => Response.json({ definition, digest: 'a'.repeat(64) }))
  return api.calls(draftCalls).draftBase('studio', new AbortController().signal)
}

it('keeps extra signed fields and validates every value read by the settings panels', async () => {
  const valid = await read({ extra: 'keep' })
  expect(valid.definition).toMatchObject({ extra: 'keep' })
  const { agents, root, people } = vectors.definition
  for (const bad of [
    { nodes: [{ label: 'Unknown' }] },
    { agents: [{ ...agents[0], job: [] }] },
    { agents: [{ ...agents[0], runsOn: { product: 'test', effort: false } }] },
    { agents: [{ ...agents[0], brief: {} }] },
    { people: [{ ...people[0], account: null }] },
    { root: { ...root, delegations: [{ ...root.delegations[0], account: 0 }] } },
    { root: { ...root, agentDelegations: [{ ...root.agentDelegations[0], units: 1 }] } },
    { root: { ...root, agentDelegations: [{ ...root.agentDelegations[0], weeklyBudgetCeilingUsd: 'none' }] } },
  ]) await expect(read(bad)).rejects.toMatchObject({ status: 503 })
})
