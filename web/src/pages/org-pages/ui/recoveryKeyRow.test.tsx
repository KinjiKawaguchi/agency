import { act, screen, waitFor, within } from '@testing-library/react'
import { createApiClient } from '@/api/client'
import { refreshQueries, renderApp } from '@/test/render'
import { createTestNode } from '@/test/testDevice'
import { warmInbox } from '@/test/warmPages'

beforeAll(() => warmInbox())

const MADE_AT = '2026-12-03T12:00:00Z'
const link = () => screen.queryByRole('link', { name: 'Recovery key' })

describe('the recovery key page of the organization', () => {
  it('is the last page under the organization in the menu, for who holds a root key on this node', async () => {
    renderApp({ path: '/org', node: createTestNode({ members: true, history: 3, recoveryKeys: { acme: { isSet: true, madeAt: MADE_AT } } }), enrolled: true })
    await screen.findByRole('link', { name: 'Recovery key' })
    const pages = within(screen.getByRole('list', { name: 'Organization' })).getAllByRole('link')
    expect(pages.at(-1)).toHaveTextContent('Recovery key')
  })

  it('says its name in Japanese with the owner’s words', async () => {
    renderApp({ path: '/org', node: createTestNode({ recoveryKeys: { acme: { isSet: true } } }), enrolled: true, locale: 'ja' })
    expect(await screen.findByRole('link', { name: 'リカバリーキー' })).toBeInTheDocument()
  })

  it('is not there for a member the node hosts, whom its address leads to their decisions', async () => {
    const { history } = renderApp({ path: '/org?page=recoveryKey', node: createTestNode({ guest: { member: 'carol', label: 'Carol' } }), enrolled: true })
    await screen.findByRole('link', { name: /^Inbox/ })
    await waitFor(() => expect(history.location.pathname).toBe('/desk'))
    expect(link()).toBeNull()
  })

  it('has no row until the node has said whose root key it holds', async () => {
    let release: () => void = () => undefined
    const node = createTestNode({ recoveryKeys: { acme: { isSet: true } } })
    const held = new Promise<void>((resolve) => {
      release = resolve
    })
    const client = createApiClient(async (request) => {
      if (new URL(request.url, 'http://mock.local').pathname === '/api/me') await held
      return node.handle(request)
    })
    renderApp({ path: '/org?page=recoveryKey', node, client, enrolled: true })
    await screen.findByRole('navigation', { name: 'Main menu' })
    expect(link()).toBeNull()
    await act(async () => release())
    expect(await screen.findByRole('link', { name: 'Recovery key' })).toHaveAttribute('aria-current', 'page')
    expect(await screen.findByText('Acme has a recovery key.')).toBeInTheDocument()
  })

  it('has no row, and the chart stands in its place, while the node cannot say who the viewer is', async () => {
    const node = createTestNode()
    const client = createApiClient(async (request) => (new URL(request.url, 'http://mock.local').pathname === '/api/me' ? new Response('{}', { status: 503 }) : node.handle(request)))
    renderApp({ path: '/org?page=recoveryKey', node, client, enrolled: true })
    // The chart reads the account too: once that read has failed, the chart says so in its own place and the rest of the screen stays.
    expect(await screen.findByRole('button', { name: 'Try again' })).toBeInTheDocument()
    expect(screen.getByRole('link', { name: 'Org chart' })).toHaveAttribute('aria-current', 'page')
    expect(link()).toBeNull()
  })

  it('keeps what the node said while a later read of it fails', async () => {
    const node = createTestNode({ recoveryKeys: { acme: { isSet: false } } })
    let isFailing = false
    const client = createApiClient(async (request) => (isFailing && new URL(request.url, 'http://mock.local').pathname === '/api/me' ? new Response('{}', { status: 503 }) : node.handle(request)))
    renderApp({ path: '/org?page=recoveryKey', node, client, enrolled: true })
    expect(await screen.findByText('Acme has no recovery key yet.')).toBeInTheDocument()
    isFailing = true
    await refreshQueries(['me'])
    expect(screen.getByText('Acme has no recovery key yet.')).toBeInTheDocument()
    expect(screen.getByRole('link', { name: 'Recovery key Not made yet' })).toBeInTheDocument()
  })
})

describe('the mark on the row of the recovery key', () => {
  type Keys = NonNullable<Parameters<typeof createTestNode>[0]>['recoveryKeys']
  const open = (recoveryKeys: Keys, options: { moreOrgs?: boolean; locale?: 'ja' } = {}) =>
    renderApp({ path: '/org', node: createTestNode({ recoveryKeys, ...(options.moreOrgs ? { moreOrgs: true } : {}) }), enrolled: true, ...options })
  afterEach(() => window.localStorage.clear())

  it('says at a glance that the key is missing, and in words for a screen reader', async () => {
    open({ acme: { isSet: false } })
    const row = await screen.findByRole('link', { name: 'Recovery key Not made yet' })
    expect(row.querySelector('.page-row-mark')).toHaveTextContent('!')
  })

  it('says it where one org of several has none, whatever the node said of the others', async () => {
    open({ acme: 'absent', lab: { isSet: false } }, { moreOrgs: true })
    expect(await screen.findByRole('link', { name: 'Recovery key Not made yet' })).toBeInTheDocument()
  })

  it('says it in Japanese', async () => {
    open({ acme: { isSet: false } }, { locale: 'ja' })
    expect(await screen.findByRole('link', { name: 'リカバリーキー まだありません' })).toBeInTheDocument()
  })

  it.each([
    ['the key is there', { acme: { isSet: true } }],
    ['the node did not say', { acme: 'absent' }],
  ] as const)('is not there where %s', async (_when, keys) => {
    open(keys)
    const row = await screen.findByRole('link', { name: 'Recovery key' })
    expect(row.querySelector('.page-row-mark')).toBeNull()
  })

  it('stands in the list that opens from the name of the page too', async () => {
    window.localStorage.setItem('agency.menu', 'folded')
    open({ acme: { isSet: false } })
    const button = await screen.findByRole('button', { name: 'Org chart' })
    const list = document.getElementById(button.getAttribute('popovertarget') ?? '') as HTMLElement
    expect(within(list).getByRole('link', { name: 'Recovery key Not made yet', hidden: true })).toBeInTheDocument()
  })
})

describe('what the recovery key page says', () => {
  const open = async (recoveryKeys: NonNullable<Parameters<typeof createTestNode>[0]>['recoveryKeys'], locale: 'en' | 'ja' = 'en') => {
    renderApp({ path: '/org?page=recoveryKey', node: createTestNode({ recoveryKeys }), enrolled: true, locale })
    await screen.findByRole('heading', { name: locale === 'en' ? 'Recovery key' : 'リカバリーキー' })
  }

  it('names the command that makes the key, when there is none, and has no button to make it', async () => {
    await open({ acme: { isSet: false } })
    expect(await screen.findByText('Acme has no recovery key yet.')).toBeInTheDocument()
    expect(screen.getByText('agency root-recovery --org acme')).toBeInTheDocument()
    expect(screen.getByText('To make it, run this on the root key’s node:')).toBeInTheDocument()
    expect(screen.queryByRole('button', { name: /make|create|generate/i })).toBeNull()
  })

  it('names the command with --replace, and the day it was made in the viewer’s time zone, when there is a key', async () => {
    await open({ acme: { isSet: true, madeAt: MADE_AT } })
    const day = new Intl.DateTimeFormat('en', { year: 'numeric', month: 'short', day: 'numeric' }).format(new Date(MADE_AT))
    expect(await screen.findByText(`Acme has a recovery key. Made on ${day}.`)).toBeInTheDocument()
    expect(screen.getByText('agency root-recovery --org acme --replace')).toBeInTheDocument()
    expect(screen.getByText('To replace it, run this on the root key’s node:')).toBeInTheDocument()
  })

  it('leaves the day out when the node did not give one', async () => {
    await open({ acme: { isSet: true } })
    expect(await screen.findByText('Acme has a recovery key.')).toBeInTheDocument()
  })

  it('leaves the day out when what the node gave is not a time', async () => {
    await open({ acme: { isSet: true, madeAt: 'not a time' } })
    expect(await screen.findByText('Acme has a recovery key.')).toBeInTheDocument()
  })

  it('names no command when the node did not say whether there is a key', async () => {
    await open({ acme: 'absent' })
    expect(await screen.findByText('This node did not say whether Acme has a recovery key.')).toBeInTheDocument()
    expect(screen.queryByText(/agency root-recovery/)).toBeNull()
  })

  it('says where the recovery words appear, once, and never draws a list of words', async () => {
    await open({ acme: { isSet: true, madeAt: MADE_AT } })
    expect(await screen.findAllByText('The 24 recovery words appear only on the screen where the command runs. They are never shown here.')).toHaveLength(1)
    expect(within(screen.getByRole('main')).queryAllByRole('listitem')).toHaveLength(0)
  })

  it('says it all in Japanese', async () => {
    await open({ acme: { isSet: false } }, 'ja')
    expect(await screen.findByText('Acme のリカバリーキーはまだありません。')).toBeInTheDocument()
    expect(screen.getByText('作るには、組織の鍵のノードで、次を実行します。')).toBeInTheDocument()
    expect(screen.getByText('24 語のリカバリーフレーズは、コマンドを実行した画面にだけ出ます。ここには出しません。')).toBeInTheDocument()
  })
})
