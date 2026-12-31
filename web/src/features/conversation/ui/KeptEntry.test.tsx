import { act, screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { OUTBOX_STORAGE_KEY } from '@/entities/outbox'
import { renderApp } from '@/test/render'
import { createTestNode } from '@/test/testDevice'

// The box to write is a file of its own, which here comes only when the test lets it.
const box = vi.hoisted(() => {
  let come = () => undefined as void
  const isHere = new Promise<void>((resolve) => { come = resolve })
  return { isHere, come: () => come() }
})
vi.mock('./Composer', async (original) => {
  await box.isHere
  return original()
})

const TEXT = 'Please pause the deploy.'

/** Keeps a message on this device whose hour is over. */
const keepOld = (): void => {
  const id = 'c0c1c2c3c4c5c6c7c8c9cacbcccdcecf'
  const createdAt = new Date(Date.now() - 2 * 3_600_000).toISOString()
  const signed = { body: { id, org: 'acme', team: 'app', to: 'lead', text: TEXT, account: 'alice', at: createdAt }, signer: 'x', signature: 'sig' }
  const entry = { kind: 'message', id, org: 'acme', team: 'app', itemKey: `message:acme:app:${id}`, itemTitle: 'Message to Lead', text: TEXT, draft: { text: TEXT, choice: null }, signed, talkWith: 'lead', agentLabel: 'Lead', createdAt, attempts: 5, phase: 'failed', isUnreachable: true, reason: 'Failed to fetch' }
  window.localStorage.setItem(OUTBOX_STORAGE_KEY, JSON.stringify([entry]))
}

afterEach(() => window.localStorage.removeItem(OUTBOX_STORAGE_KEY))

it('keeps a message with its buttons while there is no box to take its words, and gives them to the box once it is there', async () => {
  keepOld()
  renderApp({ path: '/talk/acme/app/lead', node: createTestNode({ conversations: true }), enrolled: true })
  const row = (await within(await screen.findByRole('list', { name: 'Conversation with Lead' })).findByText(TEXT)).closest('li') as HTMLElement
  const writeAgain = await within(row).findByRole('button', { name: 'Write again' })
  expect(screen.queryByRole('textbox')).not.toBeInTheDocument()

  await userEvent.click(writeAgain)

  expect(row).toBeInTheDocument()
  expect(writeAgain).toBeEnabled()
  expect(within(row).getByRole('button', { name: 'Discard' })).toBeEnabled()
  expect(JSON.parse(window.localStorage.getItem(OUTBOX_STORAGE_KEY) ?? '[]')).toMatchObject([{ text: TEXT }])

  act(box.come)
  const field = await screen.findByRole('textbox', { name: 'Message to Lead' })
  expect(field).toHaveValue('')
  await userEvent.click(writeAgain)

  await waitFor(() => expect(field).toHaveValue(TEXT))
  expect(row).not.toBeInTheDocument()
  expect(window.localStorage.getItem(OUTBOX_STORAGE_KEY)).toBeNull()
})
