import { waitFor } from '@testing-library/react'
import { createApiClient } from '@/api/client'
import { renderApp } from '@/test/render'
import { createTestNode } from '@/test/testDevice'
import { warmUnitPages } from '@/test/warmPages'

// How often a file is asked for again by itself is in askAgain.test.ts: here the loads that go through it are noted.
const asked = vi.hoisted(() => [] as Array<() => Promise<unknown>>)
vi.mock('@/shared/lib/loading/askAgain', () => ({
  askAgain: (load: () => Promise<unknown>) => {
    asked.push(load)
    return load()
  },
}))

beforeAll(() => warmUnitPages())

describe('the code of an agent’s timeline', () => {
  it('is asked for again by itself where it does not come, as the page’s other late parts are', async () => {
    const node = createTestNode({ chart: 'sample', activity: true, conversations: true })
    renderApp({ path: '/org/acme/app?person=app-lead', node, client: createApiClient(node.handle), enrolled: true })
    await waitFor(async () => {
      const loaded = (await Promise.all(asked.map((load) => load()))) as object[]
      expect(loaded.some((module) => 'PlanPart' in module)).toBe(true)
    })
  })
})
