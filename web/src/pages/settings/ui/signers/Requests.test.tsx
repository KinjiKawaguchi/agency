import { act, screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { createApiClient } from '@/api/client'
import { deviceChangeCalls } from '@/api/calls/deviceChanges'
import type { DeviceRequest } from '@/api/clientApi'
import { deviceKeyOf, generateKeyPair } from '@/entities/device-key'
import { refreshQueries, renderApp } from '@/test/render'
import { createTestNode } from '@/test/testDevice'
import { warmInbox } from '@/test/warmPages'

beforeAll(() => warmInbox())

const APPROVE = 'The codes match: approve it'
const REFUSED = 'Could not add the device. The node did not accept it: “not this one”'
const json = (body: unknown, status = 200): Response => new Response(JSON.stringify(body), { status, headers: { 'content-type': 'application/json' } })

/** The page at a node that `labels` ask, each a minute after the one before. A test holds the node's answer to a change back, or has it refuse. */
async function page(...labels: string[]) {
  const node = createTestNode()
  const direct = createApiClient((request) => node.handle(request))
  const keys = new Map<string, string>()
  const ask = async (label: string): Promise<void> => {
    const key = await deviceKeyOf(await generateKeyPair())
    keys.set(label, key.publicKey)
    await direct.calls(deviceChangeCalls).requestDevice({ label, publicKey: key.publicKey })
  }
  for (const label of labels) await ask(label)
  const state = { sent: [] as string[], gone: [] as string[], isRefusing: false, gate: Promise.resolve() }
  const client = createApiClient(async (request) => {
    const path = new URL(request.url, 'http://mock.local').pathname
    if (path === '/api/devices' && request.method === 'GET') {
      const list = (await (await node.handle(request)).json()) as { requests: DeviceRequest[] }
      const order = [...keys.keys()]
      const requests = list.requests
        .filter((one) => !state.gone.includes(one.label))
        .map((one) => ({ ...one, requestedAt: new Date(Date.now() - (60 - order.indexOf(one.label)) * 60_000).toISOString() }))
      return json({ ...list, requests })
    }
    if (path !== '/api/devices/changes') return node.handle(request)
    const body = await request.clone().text()
    state.sent.push([...keys].find(([, key]) => body.includes(key))?.[0] ?? body)
    await state.gate
    return state.isRefusing ? json({ error: 'not this one' }, 409) : node.handle(request)
  })
  renderApp({ path: '/devices', node, enrolled: true, client })
  await screen.findByText('this device')
  const added = async (): Promise<string[]> => (await direct.devices()).orgs.flatMap((org) => org.devices.map((device) => device.label))
  return { user: userEvent.setup(), state, ask, added, refresh: () => refreshQueries() }
}

/** A line is named by what asks and by when. */
const named = (label: string): { name: RegExp } => ({ name: new RegExp(`^${label} ?\\d`) })
const line = (label: string): HTMLElement => screen.getByRole('button', named(label))
const lines = (): (string | null | undefined)[] => within(screen.getByRole('list', { name: 'Waiting for your approval' })).getAllByRole('button').map((one) => one.firstElementChild?.textContent)
/** The codes that can be compared on the screen, other than this browser's own. */
const approvable = (): (string | null)[] =>
  screen.queryAllByLabelText(/^Pairing code of (?!this device)/).filter((one) => one.closest('[hidden], [aria-hidden]') === null).map((one) => one.getAttribute('aria-label'))
function held(): { promise: Promise<void>; release: () => void } {
  let release: () => void = () => undefined
  const promise = new Promise<void>((resolve) => (release = resolve))
  return { promise, release }
}

describe('the devices that ask to be added', () => {
  it('are one whole card for one alone, and a list of closed lines for several, with no code and no approval anywhere', async () => {
    const { ask, refresh } = await page('Phone')
    expect(await screen.findByRole('button', { name: APPROVE })).toBeEnabled()
    expect(screen.queryByRole('list', { name: 'Waiting for your approval' })).not.toBeInTheDocument()
    await ask('Tablet')
    await refresh()
    await waitFor(() => expect(lines()).toEqual(['Phone', 'Tablet']))
    expect(line('Phone')).toHaveAttribute('aria-expanded', 'true')
    expect(approvable()).toEqual(['Pairing code of Phone'])
  })

  it('are approved only after the line was opened, by the keyboard as well', async () => {
    const { user, state } = await page('Phone', 'Tablet', 'Laptop')
    await waitFor(() => expect(lines()).toEqual(['Laptop', 'Tablet', 'Phone']))
    expect(screen.queryByRole('button', { name: APPROVE })).not.toBeInTheDocument()
    expect(document.querySelector('.signers-requests .signers-card')).toBeNull()
    act(() => line('Tablet').focus())
    await user.keyboard('{Enter}')
    expect(approvable()).toEqual(['Pairing code of Tablet'])
    expect(screen.getAllByRole('button', { name: APPROVE })).toHaveLength(1)
    expect(line('Tablet')).toHaveAttribute('aria-expanded', 'true')
    await user.keyboard('{Enter}')
    expect(approvable()).toEqual([])
    expect(screen.queryByRole('button', { name: APPROVE })).not.toBeInTheDocument()
    expect(state.sent).toEqual([])
  })

  it('show the code of the open one, and of no other', async () => {
    const { user } = await page('Phone', 'Tablet')
    await user.click(await screen.findByRole('button', named('Phone')))
    const code = screen.getByLabelText('Pairing code of Phone').textContent
    await user.click(line('Tablet'))
    expect(approvable()).toEqual(['Pairing code of Tablet'])
    expect(screen.getByLabelText('Pairing code of Tablet').textContent).not.toBe(code)
  })

  it('keep an approval on its way at the one it was given for, while another is open', async () => {
    const { user, state, added } = await page('Phone', 'Tablet')
    const answer = held()
    state.gate = answer.promise
    await user.click(await screen.findByRole('button', named('Phone')))
    await user.click(await screen.findByRole('button', { name: APPROVE }))
    await waitFor(() => expect(state.sent).toEqual(['Phone']))
    await user.click(line('Tablet'))
    expect(screen.getByRole('button', { name: APPROVE })).toBeEnabled()
    await user.click(line('Phone'))
    const onItsWay = within(screen.getByLabelText('Pairing code of Phone').closest<HTMLElement>('.signers-card')!).getByRole('button', { name: APPROVE })
    expect(onItsWay).toHaveAttribute('aria-busy', 'true')
    await user.click(onItsWay)
    await user.click(line('Tablet'))
    answer.release()
    expect(await screen.findByText('Phone is added.')).toBeInTheDocument()
    await waitFor(() => expect(line('Phone')).toHaveAttribute('aria-disabled', 'true'))
    expect(line('Tablet')).toHaveAttribute('aria-expanded', 'true')
    expect(approvable()).toEqual(['Pairing code of Tablet'])
    expect(state.sent).toEqual(['Phone'])
    expect(await added()).toContain('Phone')
    expect(await added()).not.toContain('Tablet')
  })

  it('keep the error of an approval in its own card, and tell it once to somebody who went on to another', async () => {
    const { user, state } = await page('Phone', 'Tablet')
    const answer = held()
    state.gate = answer.promise
    state.isRefusing = true
    await user.click(await screen.findByRole('button', named('Phone')))
    await user.click(await screen.findByRole('button', { name: APPROVE }))
    await waitFor(() => expect(state.sent).toEqual(['Phone']))
    await user.click(line('Tablet'))
    answer.release()
    expect(await screen.findByText(REFUSED, { selector: '.toast' })).toHaveClass('error')
    expect(screen.getAllByText(REFUSED, { selector: '.toast' })).toHaveLength(1)
    expect(screen.queryByRole('alert')).not.toBeInTheDocument()
    await user.click(line('Phone'))
    expect(screen.getByRole('alert')).toHaveTextContent(REFUSED)
    expect(screen.getByRole('button', { name: 'The codes match: approve again' })).toBeEnabled()
  })

  it('say the error of the open one in its card alone', async () => {
    const { user, state } = await page('Phone', 'Tablet')
    state.isRefusing = true
    await user.click(await screen.findByRole('button', named('Phone')))
    await user.click(await screen.findByRole('button', { name: APPROVE }))
    expect(await screen.findByRole('alert')).toHaveTextContent(REFUSED)
    expect(screen.getAllByText(REFUSED)).toHaveLength(1)
    expect(line('Phone')).toHaveAttribute('aria-expanded', 'true')
  })

  it('leave the last one a closed line, and take the keyboard to the next line after each approval', async () => {
    const { user, state } = await page('Phone', 'Tablet', 'Laptop')
    await user.click(await screen.findByRole('button', named('Tablet')))
    act(() => screen.getByRole('button', { name: APPROVE }).focus())
    await user.keyboard('{Enter}')
    await waitFor(() => expect(lines()).toEqual(['Laptop', 'Phone']))
    await waitFor(() => expect(line('Phone')).toHaveFocus())
    expect(screen.queryByRole('button', { name: APPROVE })).not.toBeInTheDocument()
    await user.keyboard('{Enter}')
    act(() => screen.getByRole('button', { name: APPROVE }).focus())
    await user.keyboard('{Enter}')
    await waitFor(() => expect(lines()).toEqual(['Laptop']))
    await waitFor(() => expect(line('Laptop')).toHaveFocus())
    expect(line('Laptop')).toHaveAttribute('aria-expanded', 'false')
    expect(approvable()).toEqual([])
    expect(state.sent).toEqual(['Tablet', 'Phone'])
    await user.keyboard('{Enter}')
    act(() => screen.getByRole('button', { name: APPROVE }).focus())
    await user.keyboard('{Enter}')
    await waitFor(() => expect(screen.queryByRole('heading', { name: 'Waiting for your approval' })).not.toBeInTheDocument())
    await waitFor(() => expect(document.body).toHaveFocus())
  })

  it('leave the keyboard of somebody who is elsewhere on the page where it is', async () => {
    const { user, state, refresh } = await page('Phone', 'Tablet')
    await user.click(await screen.findByRole('button', named('Phone')))
    act(() => line('Tablet').focus())
    const elsewhere = screen.getByRole('link', { name: 'Home node' })
    act(() => elsewhere.focus())
    state.gone = ['Phone']
    await refresh()
    await waitFor(() => expect(lines()).toEqual(['Tablet']))
    expect(elsewhere).toHaveFocus()
  })

  it('stay in their places while one is open, as others come and go', async () => {
    const { user, state, ask, refresh } = await page('Phone', 'Tablet', 'Laptop')
    await user.click(await screen.findByRole('button', named('Tablet')))
    await ask('Watch')
    state.gone = ['Laptop']
    await refresh()
    await waitFor(() => expect(lines()).toEqual(['Laptop', 'Tablet', 'Phone', 'Watch']))
    expect(line('Laptop')).toHaveAttribute('aria-disabled', 'true')
    await user.click(line('Laptop'))
    expect(approvable()).toEqual(['Pairing code of Tablet'])
    await user.click(line('Tablet'))
    expect(lines()).toEqual(['Watch', 'Tablet', 'Phone'])
  })
})
