import { waitFor } from '@testing-library/react'
import { createApiClient } from '../../api/client'
import { renderApp } from '../../test/render'
import { createTestNode } from '../../test/testDevice'

const NOW = new Date('2026-11-24T12:00:00Z')

/** The query strings of the reads of a unit's panels that the page made, in the order it made them. */
async function panelReadsOf(locale: 'en' | 'ja'): Promise<string[]> {
  const node = createTestNode({ chart: 'sample', now: NOW, plugins: 'sample', unitPanels: 'sample' })
  const asked: string[] = []
  const client = createApiClient(async (request) => {
    const url = new URL(request.url, 'http://mock.local')
    if (url.pathname === '/api/orgs/acme/units/app/plugins') asked.push(url.search)
    return node.handle(request)
  })
  renderApp({ path: '/org/acme/app?tab=state', locale, node, client, enrolled: true })
  await waitFor(() => expect(asked.length).toBeGreaterThan(0), { timeout: 5000 })
  return asked
}

describe('the read of a unit’s panels', () => {
  it('asks for the language the viewer reads, in Japanese', async () => {
    expect(new Set(await panelReadsOf('ja'))).toEqual(new Set(['?lang=ja']))
  })

  it('asks for the language the viewer reads, in English', async () => {
    expect(new Set(await panelReadsOf('en'))).toEqual(new Set(['?lang=en']))
  })
})
