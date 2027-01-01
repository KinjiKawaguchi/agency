import { render, screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import type { Me } from '@/api/clientApi'
import { createApiClient } from '@/api/client'
import { createMockNode } from '@/mock/node'
import { I18nProvider } from '@/i18n'
import { createFormatters } from '@/i18n/format'
import { heldNode } from '@/test/heldNode'
import { refreshQueries, renderApp } from '@/test/render'
import { isId, recoveriesOf } from '../model/recoveries'
import { RecoveryNotice } from './RecoveryNotice'
import { warmInbox } from '@/test/warmPages'

beforeAll(() => warmInbox())

const AT = '2026-12-01T09:30:00Z'
const STARTED = { takesEffectAt: AT, newRootKey: 'b7c8d9e0f1a2', replacesRecoveryKey: true }
/** The same node, which says of these orgs that this node does not hold their root key (the viewer is a member, not the root's owner). */
const heldByOthers = (node: ReturnType<typeof createMockNode>, ...orgs: string[]) =>
  createApiClient(async (request) => {
    const reply = await node.handle(request)
    if (new URL(request.url, 'http://mock.local').pathname !== '/api/me') return reply
    const me = (await reply.json()) as { orgs: Array<{ id: string; isRoot: boolean }> }
    return new Response(JSON.stringify({ ...me, orgs: me.orgs.map((org) => (orgs.includes(org.id) ? { ...org, isRoot: false } : org)) }), { headers: { 'content-type': 'application/json' } })
  })
const note = () => screen.findByRole('status', { name: /Recovery of an org|組織の鍵の復旧/ })
const notice = () => screen.findByRole('alert', { name: /Recovery of an org|組織の鍵の復旧/ })

const warning = () => document.querySelector<HTMLElement>('.recovery-notice') as HTMLElement
const rows = () => within(warning()).getAllByRole('button')
/** What stands behind the row of an org, after a press on it. */
async function unfolded(name: string): Promise<HTMLElement> {
  const row = rows().find((one) => one.textContent?.startsWith(name)) as HTMLElement
  await userEvent.click(row)
  expect(row).toHaveAttribute('aria-expanded', 'true')
  return row.parentElement?.querySelector('.notice-why') as HTMLElement
}

describe('a recovery of an org that waits', () => {
  it('says when recovery can be finished and gives the command that cancels it', async () => {
    renderApp({ node: createMockNode({ recoveries: { acme: STARTED } }), path: '/desk', enrolled: true })
    const one = await notice()
    const time = createFormatters('en').dateTime(AT)
    expect(one).toHaveTextContent('A recovery of Acme was started.')
    expect(one).toHaveTextContent(`The recovery can be finished from ${time}.`)
    expect(one).toHaveTextContent('If this wasn’t you, cancel it on the root key’s node: agency root-cancel-recovery --org acme')
    expect(within(one).getByText('agency root-cancel-recovery --org acme').tagName).toBe('CODE')
    expect(one).toHaveTextContent('New root key: b7c8d9e0f1a2')
    expect(one).toHaveTextContent('It also replaces the recovery key.')
    const briefing = (await screen.findAllByRole('heading', { level: 1 }))[0]
    expect(one.compareDocumentPosition(briefing as Node) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy()
  })

  it('cannot be dismissed: it has no button and no link to close it, and a symbol that is not the only sign', async () => {
    renderApp({ node: createMockNode({ recoveries: { acme: STARTED } }), path: '/desk', enrolled: true })
    const one = await notice()
    expect(within(one).queryAllByRole('button')).toHaveLength(0)
    expect(within(one).queryAllByRole('link')).toHaveLength(0)
    expect(one.querySelector('[aria-hidden="true"]')).toHaveTextContent('⚠')
    expect(one).toHaveTextContent('A recovery of Acme was started.')
  })

  it('leaves out the time when the node kept no record of the start, and the lines that do not apply', async () => {
    renderApp({ node: createMockNode({ recoveries: { acme: {} } }), path: '/desk', enrolled: true })
    const one = await notice()
    expect(one.textContent).toBe('⚠︎A recovery of Acme was started.If this wasn’t you, cancel it on the root key’s node: agency root-cancel-recovery --org acme')
  })

  it('has a row for each org where there are more, the label for people and the id for the command', async () => {
    renderApp({ node: createMockNode({ moreOrgs: true, recoveries: { acme: {}, lab: { takesEffectAt: AT } } }), path: '/desk', enrolled: true })
    expect((await notice()).textContent).toBe(`Recoveries of 2 orgs were started.The first can be finished from ${createFormatters('en').dateTime(AT)}.`)
    expect(rows().map((row) => row.textContent)).toEqual(['AcmeHow to cancel it', 'LabHow to cancel it'])
    expect(await unfolded('Lab')).toHaveTextContent('--org lab')
    expect(screen.getAllByRole('alert', { name: /Recovery of an org/ })).toHaveLength(1)
  })

  it('is not there for an org with none', async () => {
    renderApp({ node: createMockNode({ moreOrgs: true, recoveries: { lab: {} } }), path: '/desk', enrolled: true })
    expect(await notice()).toHaveTextContent('Lab')
    expect(screen.queryByText(/A recovery of Acme/)).not.toBeInTheDocument()
    expect(screen.queryByText(/A recovery of Club/)).not.toBeInTheDocument()
  })

  it('shows nothing before the node has answered, and then it is there', async () => {
    const node = createMockNode({ recoveries: { acme: STARTED } })
    const { client, release } = heldNode(node, ['/api/me'])
    renderApp({ node, client, path: '/desk', enrolled: true })
    expect(await screen.findByText('Reading the requests.')).toBeInTheDocument()
    expect(screen.queryByRole('alert', { name: /Recovery of an org/ })).not.toBeInTheDocument()
    release()
    expect(await notice()).toBeInTheDocument()
  })

  it('goes when the node stops saying it waits: it was cancelled', async () => {
    const node = createMockNode({ recoveries: { acme: STARTED } })
    renderApp({ node, path: '/desk', enrolled: true })
    await notice()
    node.cancelRecovery('acme')
    await refreshQueries(['me'])
    await waitFor(() => expect(screen.queryByRole('alert', { name: /Recovery of an org/ })).not.toBeInTheDocument())
  })

  it('is not there when no org has one', async () => {
    renderApp({ path: '/desk', enrolled: true })
    await screen.findByRole('heading', { level: 1 })
    expect(screen.queryByRole('alert', { name: /Recovery of an org/ })).not.toBeInTheDocument()
  })

  it('says it in Japanese with the glossary’s words, and keeps the command whole', async () => {
    renderApp({ node: createMockNode({ recoveries: { acme: STARTED } }), path: '/desk', enrolled: true, locale: 'ja' })
    const one = await notice()
    const time = createFormatters('ja').dateTime(AT)
    expect(one).toHaveTextContent('Acme の組織の鍵の復旧が始まりました。')
    expect(one).toHaveTextContent(`${time}から復旧の手続きを終えられます。`)
    expect(one).toHaveTextContent('新しい組織の鍵: b7c8d9e0f1a2')
    expect(one).toHaveTextContent('リカバリーキーも取り替えます。')
    expect(one).toHaveTextContent('心当たりがないときは、組織の鍵のノードで取り消してください: agency root-cancel-recovery --org acme')
  })
})

describe('the command that cancels it', () => {
  const withId = (id: string) => {
    const node = createMockNode({ recoveries: { acme: STARTED } })
    return createApiClient(async (request) => {
      const reply = await node.handle(request)
      if (new URL(request.url, 'http://mock.local').pathname !== '/api/me') return reply
      const me = (await reply.json()) as { orgs: Array<{ id: string }> }
      return new Response(JSON.stringify({ ...me, orgs: me.orgs.map((org) => ({ ...org, id })) }), { headers: { 'content-type': 'application/json' } })
    })
  }
  const odd = ['acme; rm -rf ~', '$(id)', 'Acme', 'a b', '-acme', 'acme_x', '', 'a'.repeat(41), 'acme\n']
  const rendered = (id: string, locale: 'en' | 'ja' = 'en') => renderApp({ node: createMockNode({ recoveries: { acme: STARTED } }), client: withId(id), path: '/desk', enrolled: true, locale })

  it('is not made of an id the node would not have made: only its name is shown, and where to run it', async () => {
    for (const id of odd.filter((one) => one !== '')) {
      const view = rendered(id)
      const one = await notice()
      expect(one.textContent, JSON.stringify(id)).not.toContain('--org')
      if (id !== 'Acme') expect(one.textContent, JSON.stringify(id)).not.toContain(id)
      expect(one).toHaveTextContent('cancel it on the root key’s node by running agency root-cancel-recovery for this org.')
      expect(within(one).getByText('agency root-cancel-recovery').tagName).toBe('CODE')
      view.unmount()
    }
  })

  it('says the same in Japanese, with the command’s name and no id', async () => {
    rendered('$(id)', 'ja')
    const one = await notice()
    expect(one).toHaveTextContent('心当たりがないときは、組織の鍵のノードで、この組織を指定して agency root-cancel-recovery を実行し、取り消してください。')
    expect(one.textContent).not.toContain('$(id)')
  })

  it('is made of an id that is one, with its hyphens and digits', async () => {
    rendered('acme-2')
    expect(await notice()).toHaveTextContent('agency root-cancel-recovery --org acme-2')
  })

  it('follows the node’s rule for an id', () => {
    expect(['a', 'acme', 'acme-2', '0-a', 'a'.repeat(40)].map(isId)).toEqual([true, true, true, true, true])
    expect(odd.map(isId)).toEqual(Array(odd.length).fill(false))
  })
})

describe('a recovery of an org whose root key is on another node', () => {
  it('says when the remote recovery can be finished and who can cancel it, with no command to run', async () => {
    const node = createMockNode({ recoveries: { acme: STARTED } })
    renderApp({ node, client: heldByOthers(node, 'acme'), path: '/desk', enrolled: true })
    const one = await note()
    const time = createFormatters('en').dateTime(AT)
    expect(one).toHaveTextContent('Acme’s root key is being recovered.')
    expect(one).toHaveTextContent(`The recovery can be finished from ${time}.`)
    expect(one).toHaveTextContent('Its owner can cancel it.')
    expect(one).toHaveTextContent('New root key: b7c8d9e0f1a2')
    expect(one).toHaveTextContent('It also replaces the recovery key.')
    expect(one.textContent).not.toMatch(/root-cancel-recovery|If this wasn/)
    expect(one.querySelector('code')).toBeNull()
    expect(within(one).queryAllByRole('button')).toHaveLength(0)
    expect(screen.queryByRole('alert', { name: /Recovery of an org/ })).not.toBeInTheDocument()
  })

  it('leaves the time out when the node kept no record of the start, and keeps the last sentence', async () => {
    const node = createMockNode({ recoveries: { acme: {} } })
    renderApp({ node, client: heldByOthers(node, 'acme'), path: '/desk', enrolled: true })
    expect((await note()).textContent).toBe('⚠︎Acme’s root key is being recovered.Its owner can cancel it.')
  })

  it('is told apart for each org: the command for the org it holds, and none for the other', async () => {
    const node = createMockNode({ moreOrgs: true, recoveries: { acme: {}, lab: {} } })
    renderApp({ node, client: heldByOthers(node, 'lab'), path: '/desk', enrolled: true })
    await notice()
    expect(rows().map((row) => row.textContent)).toEqual(['AcmeHow to cancel it', 'Lab'])
    expect((await unfolded('Lab')).textContent).toBe('Lab’s root key is being recovered.Its owner can cancel it.')
    expect(await unfolded('Acme')).toHaveTextContent('--org acme')
    expect(screen.getAllByText(/root-cancel-recovery/)).toHaveLength(1)
  })

  it('says it in Japanese with the words the Apple apps use', async () => {
    const node = createMockNode({ recoveries: { acme: STARTED } })
    renderApp({ node, client: heldByOthers(node, 'acme'), path: '/desk', enrolled: true, locale: 'ja' })
    const one = await note()
    const time = createFormatters('ja').dateTime(AT)
    expect(one).toHaveTextContent('Acme の組織の鍵の復旧が進んでいます。')
    expect(one).toHaveTextContent(`${time}から復旧の手続きを終えられます。`)
    expect(one).toHaveTextContent('取り消せるのは、その組織の鍵のノードの管理者です。')
    expect(one.textContent).not.toMatch(/root-cancel-recovery|心当たり/)
  })
})

describe('how the node says a recovery waits', () => {
  const org = { id: 'acme', label: 'Acme', isRoot: true, teams: [] }

  it('is for the root’s owner only when the node says it holds the root key, and for no one else when it does not say', () => {
    for (const isRoot of [false, undefined, null, 'true', 1]) expect(recoveriesOf({ ...me({}), orgs: [{ ...org, isRoot, recovery: {} }] } as never)[0]?.isRoot, String(isRoot)).toBe(false)
  })
  const me = (recovery: unknown) => ({ account: { id: 'alice', label: 'Alice', fingerprint: 'a1' }, orgs: [{ ...org, recovery }], funding: [] })

  it('reads an object, and nothing else counts', () => {
    expect(recoveriesOf(me({}) as never)).toEqual([{ org: { id: 'acme', label: 'Acme' }, isRoot: true, replacesRecoveryKey: false }])
    for (const recovery of [undefined, null, 'soon', 7, true]) expect(recoveriesOf(me(recovery) as never), String(recovery)).toEqual([])
  })

  it('takes a time and a key only when they are text, and the replacement only when it is true', () => {
    expect(recoveriesOf(me({ takesEffectAt: AT, newRootKey: 'ab', replacesRecoveryKey: true }) as never)[0]).toEqual({ org: { id: 'acme', label: 'Acme' }, isRoot: true, takesEffectAt: AT, newRootKey: 'ab', replacesRecoveryKey: true })
    expect(recoveriesOf(me({ takesEffectAt: '', newRootKey: 5, replacesRecoveryKey: 'yes' }) as never)[0]).toEqual({ org: { id: 'acme', label: 'Acme' }, isRoot: true, replacesRecoveryKey: false })
  })
})

describe('the recoveries of many orgs', () => {
  const org = (n: number, isRoot = true, recovery: object | null = STARTED) => ({ id: `org-${n}`, label: `Org ${n}`, isRoot, teams: [], ...(recovery === null ? {} : { recovery }) })
  const viewer = (orgs: readonly object[]) => ({ account: { id: 'alice', label: 'Alice', fingerprint: 'a1' }, orgs, funding: [] }) as unknown as Me
  const drawn = (orgs: readonly object[], locale: 'en' | 'ja' = 'en') => {
    const page = (now: readonly object[]) => <I18nProvider initial={locale}><RecoveryNotice me={viewer(now)} /></I18nProvider>
    const view = render(page(orgs))
    return { unmount: view.unmount, again: (now: readonly object[]) => view.rerender(page(now)) }
  }
  const upTo = (count: number) => Array.from({ length: count }, (_, n) => org(n + 1))
  const line = () => within(warning()).getByRole('alert')

  it.each([2, 3, 40])('are one warning with a row for each of %i', (count) => {
    drawn(upTo(count))
    expect(document.querySelectorAll('.recovery-notice')).toHaveLength(1)
    expect(line()).toHaveTextContent(`Recoveries of ${count} orgs were started.`)
    expect(rows()).toHaveLength(count)
  })

  it('say behind each row all that is said of one alone, out of reach until it is unfolded', async () => {
    const { unmount } = drawn([org(1)])
    const alone = warning().querySelector('.recovery-body')?.innerHTML
    expect(alone).toContain('agency root-cancel-recovery --org org-1')
    unmount()
    drawn([org(1), org(2)])
    expect(rows()[0]?.parentElement?.querySelector('.notice-why')?.closest('[inert]')).not.toBeNull()
    const open = await unfolded('Org 1')
    expect(open.innerHTML).toBe(alone)
    expect(open.closest('[inert]')).toBeNull()
  })

  it('say while closed from when the first of them can be finished, whoever can cancel it and wherever it stands', () => {
    const at = (time: string) => ({ ...STARTED, takesEffectAt: time })
    drawn([org(1, true, at('2026-12-03T00:00:00Z')), org(2, false, at('2026-12-02T00:00:00Z')), org(3, true, at('2026-12-02T08:00:00Z')), org(4, true, at('2026-12-01')), org(5, true, {})])
    expect(line()).toHaveTextContent(`The first can be finished from ${createFormatters('en').dateTime('2026-12-02T00:00:00Z')}.`)
  })

  it('say no moment where the node gives none that is one', () => {
    drawn([org(1, true, {}), org(2, true, { takesEffectAt: 'soon' })])
    expect(line().textContent).toBe('Recoveries of 2 orgs were started.')
  })

  it('name first those this viewer can cancel, each kind in the order of the node', () => {
    drawn([org(1, false), org(2), org(3, false), org(4)])
    expect(rows().map((row) => row.textContent)).toEqual(['Org 2How to cancel it', 'Org 4How to cancel it', 'Org 1', 'Org 3'])
  })

  it('are told quietly where none of them is for this viewer to cancel', () => {
    drawn([org(1, false), org(2, false)])
    expect(within(warning()).getByRole('status')).toHaveTextContent('Recoveries of 2 orgs were started.')
    expect(within(warning()).queryByRole('alert')).toBeNull()
  })

  it('keep the rows out of what is read aloud, and read the line again once another org is among them', () => {
    const { again } = drawn([org(1), org(2)])
    const before = line()
    expect(within(before).queryByRole('button')).toBeNull()
    again([org(1), org(2)])
    expect(line()).toBe(before)
    again([org(1), org(3)])
    expect(line()).not.toBe(before)
    expect(line()).toHaveTextContent('Recoveries of 2 orgs were started.')
  })

  it('have no way to be closed, and are one in full again once the others have ended', () => {
    const { again } = drawn([org(1), org(2), org(3, true, null)])
    expect(rows()).toHaveLength(2)
    expect(within(warning()).queryAllByRole('link')).toHaveLength(0)
    again([org(1, true, null), org(2)])
    expect(screen.getByRole('alert', { name: 'Recovery of an org' })).toHaveTextContent('A recovery of Org 2 was started.')
    expect(within(warning()).queryAllByRole('button')).toHaveLength(0)
  })

  it('leave nothing behind once none waits', () => {
    const { again } = drawn([org(1), org(2)])
    again([org(1, true, null), org(2, true, null)])
    expect(document.querySelector('.recovery-notice')).toBeNull()
  })

  it('are said in Japanese', () => {
    drawn([org(1), org(2, false)], 'ja')
    expect(line().textContent).toBe(`2 組織で、組織の鍵の復旧が始まりました。最も早いものは、${createFormatters('ja').dateTime(AT)}から復旧の手続きを終えられます。`)
    expect(rows().map((row) => row.textContent)).toEqual(['Org 1取り消し方', 'Org 2'])
  })
})
