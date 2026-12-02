import { act, waitFor, within } from '@testing-library/react'
import { createApiClient } from '../../../api/client'
import { currentQueryClient, renderApp } from '../../../test/render'
import { createTestNode } from '../../../test/testDevice'

const results = () => {
  const nav = document.querySelector<HTMLElement>('nav.unit-tabs')
  return nav === null ? null : within(nav).queryByRole('link', { name: 'Results' })
}
const answerOf = (body: unknown, status: number) => new Response(JSON.stringify(body), { status, headers: { 'content-type': 'application/json' } })

// A refused read that is asked again is pending with no error until it answers; the row must not take the viewer's tab back for that time.
it.each(['state', 'goal'])('does not bring the Results link back while a refused read is asked again (on the %s tab)', async (tab) => {
  const node = createTestNode({ chart: 'sample', outcomes: true, now: new Date('2026-11-24T12:00:00Z') })
  const client = createApiClient((request) =>
    new URL(request.url, 'http://mock.local').pathname === '/api/orgs/acme/outcomes'
      ? new Promise((resolve) => setTimeout(() => resolve(answerOf({ error: 'not yours' }, 403)), 50))
      : node.handle(request),
  )
  renderApp({ path: `/org/acme/dev?tab=${tab}`, node, client, enrolled: true, retryDelays: [] })
  await waitFor(() => expect(document.querySelector('nav.unit-tabs')).not.toBeNull(), { timeout: 8000 })
  await waitFor(() => expect(results()).not.toBeInTheDocument())
  let hasSeenResults = false
  const watch = new MutationObserver(() => {
    if (results() !== null) hasSeenResults = true
  })
  watch.observe(document.body, { childList: true, subtree: true })
  await act(async () => {
    await currentQueryClient().refetchQueries({ queryKey: ['outcomes'] })
  })
  await act(async () => {
    await currentQueryClient().resetQueries({ queryKey: ['outcomes'] })
  })
  await new Promise((resolve) => setTimeout(resolve, 300))
  watch.disconnect()
  expect(hasSeenResults).toBe(false)
}, 20000)
