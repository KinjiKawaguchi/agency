import { act, screen, waitFor } from '@testing-library/react'
import { createApiClient } from '@/api/client'
import { renderApp } from '@/test/render'
import { createTestNode } from '@/test/testDevice'

// The files of the inbox come only when the test says so: what stands on the screen, and what is asked of the node, before they are here.
const files = vi.hoisted(() => ({ arrive: undefined as (() => void) | undefined }))
vi.mock('./ui/DeskPage', async (importOriginal) => {
  await new Promise<void>((resolve) => (files.arrive = resolve))
  return importOriginal()
})

it('stands in its own shape within the frame while its files come, with the node asked meanwhile, and then opens the request that the address names', async () => {
  const node = createTestNode()
  const asked: string[] = []
  const client = createApiClient((request) => {
    asked.push(new URL(request.url, 'http://mock.local').pathname)
    return node.handle(request)
  })
  renderApp({ path: '/desk?item=acme:app:r-20261124-110000-a1b2', node, client, enrolled: true })

  expect(await screen.findByRole('navigation', { name: 'Main menu' })).toBeInTheDocument()
  expect(await screen.findByRole('heading', { level: 1, name: 'Inbox' })).toBeInTheDocument()
  expect(document.querySelectorAll('.inbox-card-shape')).not.toHaveLength(0)
  await waitFor(() => expect(asked).toEqual(expect.arrayContaining(['/api/me', '/api/orgs/acme/teams/app/view', '/api/decisions'])))
  expect(screen.queryByRole('article')).not.toBeInTheDocument()

  await waitFor(() => expect(files.arrive).toBeDefined())
  await act(async () => files.arrive?.())
  expect(await screen.findByRole('heading', { level: 2, name: 'Which database should the app use in production?' })).toBeInTheDocument()
  expect(document.querySelector('.inbox-card-shape')).toBeNull()
})
