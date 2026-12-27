import { act, screen, waitFor, within } from '@testing-library/react'
import { createApiClient } from '@/api/client'
import { refreshQueries, renderApp } from '@/test/render'
import { createTestNode } from '@/test/testDevice'

const MADE_AT = '2026-12-03T12:00:00Z'
const rowName = /^Recovery key/

describe('the recovery key row of the settings', () => {
  it('is in the security group, after the browsers and apps, and says the key is made', async () => {
    renderApp({ path: '/settings', node: createTestNode({ recoveryKeys: { acme: { isSet: true, madeAt: MADE_AT } } }), enrolled: true })
    const row = await screen.findByRole('button', { name: rowName })
    expect(row).toHaveTextContent('Made')
    const names = screen.getAllByRole('button').map((button) => button.textContent ?? '')
    expect(names.findIndex((name) => name.startsWith('Recovery key'))).toBe(names.findIndex((name) => name.startsWith('Browsers and apps that sign')) + 1)
  })

  it('says the key is not made yet, and that the node did not say when it left it out', async () => {
    const { unmount } = renderApp({ path: '/settings', node: createTestNode({ recoveryKeys: { acme: { isSet: false } } }), enrolled: true })
    expect(await screen.findByRole('button', { name: rowName })).toHaveTextContent('Not made yet')
    unmount()
    renderApp({ path: '/settings', node: createTestNode({ recoveryKeys: { acme: 'absent' } }), enrolled: true })
    expect(await screen.findByRole('button', { name: rowName })).toHaveTextContent('Not known')
  })

  it('says it in Japanese with the owner’s words', async () => {
    renderApp({ path: '/settings', node: createTestNode({ recoveryKeys: { acme: { isSet: true } } }), enrolled: true, locale: 'ja' })
    expect(await screen.findByRole('button', { name: /^復旧の鍵/ })).toHaveTextContent('あります')
  })

  it('says the worst of several orgs', async () => {
    renderApp({ path: '/settings', node: createTestNode({ moreOrgs: true, recoveryKeys: { acme: { isSet: true }, lab: { isSet: false }, club: { isSet: true } } }), moreOrgs: true, enrolled: true })
    expect(await screen.findByRole('button', { name: rowName })).toHaveTextContent('Not made yet')
  })

  it('is not there for a member the node hosts', async () => {
    renderApp({ path: '/settings', node: createTestNode({ guest: { member: 'carol', label: 'Carol' } }), enrolled: true })
    await screen.findByRole('button', { name: /^Browsers and apps/ })
    expect(screen.queryByRole('button', { name: rowName })).toBeNull()
  })

  it('shows a bar, not a word, until the node has answered the viewer, and has no row while it is not known whose root key it holds', async () => {
    let release: () => void = () => undefined
    const node = createTestNode({ recoveryKeys: { acme: { isSet: true } } })
    const held = new Promise<void>((resolve) => {
      release = resolve
    })
    const client = createApiClient(async (request) => {
      if (new URL(request.url, 'http://mock.local').pathname === '/api/me') await held
      return node.handle(request)
    })
    renderApp({ path: '/settings', node, client, enrolled: true })
    await waitFor(() => expect(screen.queryByRole('button', { name: rowName })).toBeNull())
    await act(async () => release())
    expect(await screen.findByRole('button', { name: rowName })).toHaveTextContent('Made')
  })

  it('has no row, and no failure of its own, while the node cannot say who the viewer is', async () => {
    const node = createTestNode()
    const client = createApiClient(async (request) => (new URL(request.url, 'http://mock.local').pathname === '/api/me' ? new Response('{}', { status: 503 }) : node.handle(request)))
    renderApp({ path: '/settings', node, client, enrolled: true })
    await screen.findByRole('button', { name: /^Browsers and apps/ })
    await waitFor(() => expect(screen.queryByRole('button', { name: rowName })).toBeNull())
  })

  it('keeps what the node said while a later read of it fails', async () => {
    const node = createTestNode({ recoveryKeys: { acme: { isSet: false } } })
    let isFailing = false
    const client = createApiClient(async (request) => (isFailing && new URL(request.url, 'http://mock.local').pathname === '/api/me' ? new Response('{}', { status: 503 }) : node.handle(request)))
    renderApp({ path: '/settings', node, client, enrolled: true })
    expect(await screen.findByRole('button', { name: rowName })).toHaveTextContent('Not made yet')
    isFailing = true
    await refreshQueries(['me'])
    expect(screen.getByRole('button', { name: rowName })).toHaveTextContent('Not made yet')
  })
})

describe('the open recovery key row', () => {
  const open = async (recoveryKeys: NonNullable<Parameters<typeof createTestNode>[0]>['recoveryKeys'], locale: 'en' | 'ja' = 'en') => {
    renderApp({ path: '/settings?item=recoveryKey', node: createTestNode({ recoveryKeys }), enrolled: true, locale })
    await screen.findByRole('heading', { name: locale === 'en' ? 'Recovery key' : '復旧の鍵' })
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
    expect(await screen.findByText('Acme の復旧の鍵はまだありません。')).toBeInTheDocument()
    expect(screen.getByText('作るには、組織の鍵のノードで、次を実行します。')).toBeInTheDocument()
    expect(screen.getByText('24 語のリカバリーフレーズは、コマンドを実行した画面にだけ出ます。ここには出しません。')).toBeInTheDocument()
  })
})
