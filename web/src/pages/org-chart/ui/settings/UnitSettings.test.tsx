import { Suspense } from 'react'
import { QueryClient, QueryClientProvider } from '@tanstack/react-query'
import { render, screen, waitFor } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import type { Custody, Me, OrgChart, RootChangeRef } from '@/api/clientApi'
import { createApiClient } from '@/api/client'
import { ApiProvider } from '@/api/context'
import { I18nProvider } from '@/i18n'
import { renderApp } from '@/test/render'
import { createTestNode } from '@/test/testDevice'
import UnitSettings from './UnitSettings'

const chartWith = (talkCustody: Custody[] | undefined): OrgChart => ({
  org: 'acme', label: 'Sample', version: 3, shape: 2,
  units: [
    { id: 'dev', label: 'Dev', holds: { people: 1, agents: 1 } },
    { id: 'app', label: 'App', parent: 'dev', team: { node: 'https://node.example.com', ...(talkCustody === undefined ? {} : { talkCustody }) }, holds: { people: 0, agents: 1 } },
  ],
  members: [],
})

const held = (custody: Custody[]): RootChangeRef => ({ id: 'talk-1', org: 'acme', kind: 'setTalkCustody', member: 'alice', team: 'app', custody, what: 'let browsers write to the agents of team "App"', receivedAt: '2026-12-06T00:00:00Z' })

function show(options: { unit?: string; custody?: Custody[]; root?: boolean; capability?: boolean; held?: RootChangeRef[]; signed?: boolean; writeStatus?: number; locale?: 'en' | 'ja' } = {}) {
  const writes: { path: string; body: unknown }[] = []
  let rootChanges = options.held
  const me = (): Me => ({ account: { id: 'alice', label: 'Alice', fingerprint: 'a1' }, orgs: [{ id: 'acme', label: 'Sample', isRoot: options.root !== false, teams: [] }], funding: [], ...(rootChanges === undefined ? {} : { rootChanges }) })
  const api = createApiClient(async request => {
    const path = new URL(request.url).pathname
    if (request.method === 'POST') {
      const body = await request.json() as { custody: Custody[] }
      writes.push({ path, body })
      if (options.writeStatus !== undefined) return Response.json({ error: 'team app already takes messages from hardware' }, { status: options.writeStatus })
      if (options.signed) return Response.json({ org: 'acme', team: 'app', version: 4 })
      rootChanges = [held(body.custody)]
      return Response.json({ pending: 'talk-1', message: 'Sign it' }, { status: 202 })
    }
    if (path === '/api/about') return Response.json({ capabilities: options.capability === false ? [] : ['talkCustodyChanges'] })
    if (path === '/api/me') return Response.json(me())
    throw new Error(`Unexpected call ${path}`)
  })
  const client = new QueryClient({ defaultOptions: { queries: { retry: false } } })
  const chart = chartWith(options.custody)
  const gearSlot = document.body.appendChild(document.createElement('span'))
  render(<I18nProvider initial={options.locale ?? 'en'}><ApiProvider client={api}><QueryClientProvider client={client}><Suspense fallback="Reading">
    <UnitSettings org="acme" chart={chart} unit={options.unit ?? 'app'} gearSlot={gearSlot} />
  </Suspense></QueryClientProvider></ApiProvider></I18nProvider>)
  return { writes, client, gearSlot, signed: async () => { rootChanges = undefined; await client.invalidateQueries({ queryKey: ['me'] }) } }
}

/** Opens the settings by the gear, which has the unit's name. */
const openSettings = async () => userEvent.click(await screen.findByRole('button', { name: /^Settings of App$|^Appの設定$/ }))

it('opens the owner’s settings for a unit without a team of its own', async () => {
  renderApp({ path: '/org/acme/product', node: createTestNode({ chart: 'sample' }), enrolled: true })
  await userEvent.click(await screen.findByRole('button', { name: 'Settings of Product' }))
  expect(await screen.findByRole('textbox', { name: 'Name' })).toHaveValue('Product')
})

describe('who may write to a team’s agents, in the settings of its unit', () => {
  it('shows the org’s setting and asks to let browsers write, with the caution, held for the root key', async () => {
    const user = userEvent.setup()
    const { writes } = show({ custody: ['hardware'] })
    await openSettings()
    expect(await screen.findByText('Only browsers and apps that keep their key in hardware.')).toBeInTheDocument()
    expect(screen.getByText(/no agent runs on the same machine as your browser/)).toBeInTheDocument()
    await user.click(screen.getByRole('button', { name: 'Let browsers write' }))
    expect(writes).toEqual([{ path: '/api/orgs/acme/teams/app/talk-custody', body: { custody: ['hardware', 'browser'] } }])
    expect(await screen.findByText('Waiting for the root key: browsers can write once it is signed.')).toBeInTheDocument()
    expect(screen.getByText('agency root-sign')).toBeInTheDocument()
    expect(screen.getByText('Only browsers and apps that keep their key in hardware.'), 'the setting stays the org’s until it is signed').toBeInTheDocument()
    expect(screen.queryByRole('button', { name: 'Let browsers write' }), 'no dead button while it is held').toBeNull()
    expect(screen.queryByText(/no agent runs on the same machine/), 'nor the caution').toBeNull()
  })

  it('stands behind the gear, which opens it and closes it', async () => {
    show({ custody: ['hardware'] })
    const gear = await screen.findByRole('button', { name: 'Settings of App' })
    expect(gear).toHaveAttribute('aria-expanded', 'false')
    expect(screen.queryByRole('region', { name: 'Who may write to its agents' })).toBeNull()
    await userEvent.click(gear)
    expect(await screen.findByRole('region', { name: 'Who may write to its agents' })).toBeInTheDocument()
    expect(gear).toHaveAttribute('aria-expanded', 'true')
    await userEvent.click(gear)
    expect(screen.queryByRole('region', { name: 'Who may write to its agents' })).toBeNull()
  })

  it('takes browsers out with the hardware-only list', async () => {
    const user = userEvent.setup()
    const { writes } = show({ custody: ['hardware', 'browser'], signed: true })
    await openSettings()
    expect(await screen.findByText('Browsers too, besides apps that keep their key in hardware.')).toBeInTheDocument()
    expect(screen.queryByText(/no agent runs on the same machine/)).toBeNull()
    await user.click(screen.getByRole('button', { name: 'Only hardware' }))
    await waitFor(() => expect(writes).toEqual([{ path: '/api/orgs/acme/teams/app/talk-custody', body: { custody: ['hardware'] } }]))
  })

  it('says the org has not decided where its definition says nothing, which is not the hardware only', async () => {
    show({ custody: undefined, locale: 'ja' })
    await openSettings()
    expect(await screen.findByText('組織はまだ決めていません。チームのノードの設定に従います。')).toBeInTheDocument()
    expect(screen.getByRole('button', { name: 'ブラウザからも書けるようにする' })).toBeInTheDocument()
  })

  it('are brought into sight as they are opened, since the gear stays while the page scrolls, and not as they are closed', async () => {
    const scrollIntoView = vi.fn()
    Element.prototype.scrollIntoView = scrollIntoView
    try {
      show({ custody: ['hardware'] })
      await openSettings()
      expect(scrollIntoView).toHaveBeenCalledExactlyOnceWith({ block: 'nearest' })
      expect(scrollIntoView.mock.contexts[0]).toHaveClass('unit-settings')
      await openSettings()
      expect(scrollIntoView).toHaveBeenCalledTimes(1)
    } finally {
      delete (Element.prototype as { scrollIntoView?: unknown }).scrollIntoView
    }
  })

  it('shows a change already held on the owner’s desk with only its command, and the button again once it is signed', async () => {
    const user = userEvent.setup()
    const writeText = vi.fn(async () => undefined)
    Object.defineProperty(navigator, 'clipboard', { value: { writeText }, configurable: true })
    const { signed } = show({ custody: ['hardware'], held: [held(['hardware', 'browser'])] })
    await openSettings()
    expect(await screen.findByText('Waiting for the root key: browsers can write once it is signed.')).toBeInTheDocument()
    expect(screen.queryByRole('button', { name: 'Let browsers write' })).toBeNull()
    await user.click(screen.getByRole('button', { name: 'Copy' }))
    expect(writeText).toHaveBeenCalledWith('agency root-sign')
    expect(await screen.findByText('Copied.')).toBeInTheDocument()
    await signed()
    expect(await screen.findByRole('button', { name: 'Let browsers write' })).toBeEnabled()
    expect(screen.queryByRole('status')).toBeNull()
  })

  it('says the node’s refusal with its reason, quoted, as a refusal that has no code to say it', async () => {
    const user = userEvent.setup()
    show({ custody: ['hardware'], writeStatus: 409 })
    await openSettings()
    await user.click(await screen.findByRole('button', { name: 'Let browsers write' }))
    expect(await screen.findByRole('alert')).toHaveTextContent('Not changed. The node did not accept it: “team app already takes messages from hardware”')
  })

  it.each([
    [403, 'The node does not allow this.'],
    [500, 'The node could not answer just now. Try again in a moment.'],
  ])('says what the node answered (%d) in our words, and leaves its own sentence out', async (status, words) => {
    const user = userEvent.setup()
    show({ custody: ['hardware'], writeStatus: status })
    await openSettings()
    await user.click(await screen.findByRole('button', { name: 'Let browsers write' }))
    const alert = await screen.findByRole('alert')
    expect(alert).toHaveTextContent(`Not changed. ${words}`)
    expect(alert).not.toHaveTextContent('already takes messages')
  })

  it.each([
    ['a viewer who is not the owner on the root’s node', { root: false }],
    ['a node that does not take the change', { capability: false }],
    ['a unit with no team', { unit: 'dev' }],
  ])('shows nothing to %s, and gives the gear’s place back', async (_, options) => {
    const { gearSlot } = show({ custody: ['hardware'], ...options })
    await waitFor(() => expect(screen.queryByText('Reading')).toBeNull())
    await new Promise(resolve => setTimeout(resolve, 50))
    expect(screen.queryByRole('button')).toBeNull()
    expect(screen.queryByRole('region', { name: 'Who may write to its agents' })).toBeNull()
    expect(gearSlot.querySelector('.unit-gear-none')).not.toBeNull()
  })
})
