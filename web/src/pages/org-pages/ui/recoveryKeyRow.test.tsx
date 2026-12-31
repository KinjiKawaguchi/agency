import { act, screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { createApiClient } from '@/api/client'
import { createFormatters } from '@/i18n/format'
import { dayMade, loadRecoveryKeyPane } from '@/features/recovery'
import { refreshQueries, renderApp } from '@/test/render'
import { createTestNode } from '@/test/testDevice'
import { warmInbox } from '@/test/warmPages'

beforeAll(() => Promise.all([warmInbox(), loadRecoveryKeyPane()]))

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
    expect(await screen.findByRole('region', { name: 'Recovery key of Acme' })).toBeInTheDocument()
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
    expect(await screen.findByText('Not made')).toBeInTheDocument()
    isFailing = true
    await refreshQueries(['me'])
    expect(screen.getByText('Not made')).toBeInTheDocument()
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

  it.each([
    ['en', 'Recovery key Needs to be checked'],
    ['ja', 'リカバリーキー 確認が必要です'],
  ] as const)('says that a recovery was started before that a key is missing (%s)', async (locale, name) => {
    const recoveries = { acme: { takesEffectAt: '2026-12-29T08:12:00Z', newRootKey: 'b7c8d9e0f1a2' } }
    renderApp({ path: '/org', node: createTestNode({ moreOrgs: true, recoveryKeys: { acme: { isSet: true }, lab: { isSet: false } }, recoveries }), enrolled: true, locale })
    const row = await screen.findByRole('link', { name })
    expect(row.querySelector('.page-row-wrong > svg')).toBeInTheDocument()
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

type Options = NonNullable<Parameters<typeof createTestNode>[0]>
const openPage = async (options: Options, locale: 'en' | 'ja' = 'en') => {
  renderApp({ path: '/org?page=recoveryKey', node: createTestNode(options), enrolled: true, locale })
  await screen.findByRole('region', { name: locale === 'en' ? 'Recovery key of Acme' : 'Acmeのリカバリーキー' })
}
const partOf = (name: string) => within(screen.getByRole('region', { name }))
const commands = () => [...document.querySelectorAll('.command > code')].map((one) => one.textContent)
const MADE = { acme: { isSet: true, madeAt: MADE_AT } }

describe('what the recovery key page says', () => {
  it('says in the heading that there is none, and how one is made, with the command and no button that makes it', async () => {
    await openPage({ recoveryKeys: { acme: { isSet: false } } })
    expect(partOf('Recovery key of Acme').getByText('Not made')).toBeInTheDocument()
    expect(partOf('How to make it').getAllByRole('listitem')).toHaveLength(5)
    expect(partOf('How to make it').getAllByRole('listitem')[2]).toHaveTextContent('If you lose this paper, you cannot make a new recovery key.')
    expect(commands()).toEqual(['agency root-recovery --org acme'])
    expect(screen.queryByRole('region', { name: 'Make it again' })).not.toBeInTheDocument()
    expect(screen.queryByRole('button', { name: /make|create|generate/i })).toBeNull()
  })

  it('says that a new machine needs a backup besides the words: they hold nothing of the org', async () => {
    await openPage({ recoveryKeys: MADE })
    const part = partOf('Recovery key of Acme')
    expect(part.getByText(/with a backup of its data and the 24 words on paper/)).toBeInTheDocument()
    expect(document.getElementById(part.getByRole('button', { name: 'How the move goes' }).getAttribute('aria-controls') ?? '')).toHaveTextContent('The words alone are not enough.')
    expect(part.getByRole('img', { name: /the backup is put back on a new machine/ })).toBeInTheDocument()
  })

  it('says in the heading that there is one and since when, in the viewer’s time zone', async () => {
    await openPage({ recoveryKeys: MADE })
    const part = partOf('Recovery key of Acme')
    expect(part.getByText('Made')).toBeInTheDocument()
    expect(part.getByText(dayMade(MADE_AT, 'en', new Date()))).toBeInTheDocument()
    expect(screen.queryByRole('region', { name: 'How to make it' })).not.toBeInTheDocument()
  })

  it.each([['the node did not give one', { isSet: true }], ['what the node gave is not a time', { isSet: true, madeAt: 'not a time' }]])('leaves the day out when %s', async (_why, acme) => {
    await openPage({ recoveryKeys: { acme } })
    expect(partOf('Recovery key of Acme').getByText('Made')).toBeInTheDocument()
    expect(document.querySelector('.part-end small')).toBeNull()
    expect(document.body.textContent).not.toContain('not a time')
  })

  it('folds the way to new words away, and tells it as the command does it: the old words are asked for and hold until it is finished', async () => {
    const user = userEvent.setup()
    await openPage({ recoveryKeys: MADE })
    const again = partOf('Make it again')
    expect(again.queryByRole('list')).not.toBeInTheDocument()
    const open = again.getByRole('button', { name: 'Show the steps' })
    expect(open).toHaveAttribute('aria-expanded', 'false')
    await user.click(open)
    expect(again.getByRole('button', { name: 'Close' })).toHaveAttribute('aria-expanded', 'true')
    expect(again.getAllByRole('listitem')).toHaveLength(6)
    expect(commands()).toEqual(['agency root-recovery --org acme --replace', 'agency root-recover --org acme --finish'])
    expect(again.getAllByRole('listitem')[0]).toHaveTextContent('You need the words you have now.')
    expect(again.getAllByRole('listitem')[1]).toHaveTextContent('type the words you have now')
    expect(document.getElementById(again.getByRole('button', { name: 'About making it again' }).getAttribute('aria-controls') ?? '')).toHaveTextContent('Delegations to people and agents are cleared')
    expect(again.getAllByRole('listitem')[5]).toHaveTextContent('Until then the old words hold: keep both papers, and do not change the organization. A change that the root key signs ends this')
  })

  it('names no command, and draws no picture, when the node did not say whether there is a key', async () => {
    await openPage({ recoveryKeys: { acme: 'absent' } })
    expect(screen.getByText('This node did not say whether Acme has a recovery key.')).toBeInTheDocument()
    expect(commands()).toEqual([])
    expect(screen.queryByRole('img', { name: /24 words/ })).not.toBeInTheDocument()
  })

  it('has one part for each org, and the picture once, with the first org it is true of', async () => {
    await openPage({ moreOrgs: true, recoveryKeys: { acme: 'absent', lab: { isSet: false } } })
    const pictures = screen.getAllByRole('img', { name: /24 words/ })
    expect(pictures).toHaveLength(1)
    expect(screen.getByRole('region', { name: 'Recovery key of Lab' })).toContainElement(pictures[0] as HTMLElement)
    expect(commands()).toContain('agency root-recovery --org lab')
  })

  it('says it all in Japanese', async () => {
    await openPage({ recoveryKeys: { acme: { isSet: false } } }, 'ja')
    expect(screen.getByText('未作成')).toBeInTheDocument()
    expect(screen.getByRole('region', { name: '作り方' })).toBeInTheDocument()
    expect(screen.getByText(/データのバックアップと、紙に書いた24個の単語があれば、Acmeを新しいマシンに移せます。/)).toBeInTheDocument()
  })
})

describe('the picture of what the words are for', () => {
  const words = () => [...document.querySelectorAll('.rp-paper b')].map((word) => word.textContent)
  const MADE_UP = ['maple', 'river', 'candle', 'orbit', 'velvet', 'harbor']

  it.each([
    ['there is no key', { acme: { isSet: false } }],
    ['there is one', MADE],
    ['the answer holds words that it should not', { acme: { isSet: true, words: ['secret', 'words'] } as { isSet: boolean } }],
  ])('has the same made-up words where %s, and none of them is outside it', async (_when, recoveryKeys) => {
    await openPage({ recoveryKeys })
    expect(words()).toEqual(MADE_UP)
    const picture = screen.getByRole('img', { name: /24 words/ })
    const outside = (document.body.textContent ?? '').replace(picture.textContent ?? '', '')
    for (const word of [...MADE_UP, 'secret']) expect(outside).not.toContain(word)
  })
})

describe('a recovery that was started, on this page', () => {
  const AT = '2026-12-29T08:12:00Z'
  const started = () => screen.findByRole('alert', { name: 'Recovery of an org' })
  const time = createFormatters('en').dateTime(AT)

  it.each([
    ['moves the org', { takesEffectAt: AT, newRootKey: 'b7c8d9e0f1a2' }, 'A move of Acme to another machine was started', 'Once finished, this machine no longer manages the organization.'],
    ['changes the words alone', { takesEffectAt: AT, replacesRecoveryKey: true }, 'A change of the recovery key of Acme was started', 'Once finished, the words you have now no longer hold.'],
    ['is of a kind the node did not say', { takesEffectAt: AT }, 'A recovery of Acme was started', `The recovery can be finished from ${time}.`],
  ])('says what it does when it %s, with the command that cancels it', async (_what, recovery, title, until) => {
    await openPage({ recoveryKeys: MADE, recoveries: { acme: recovery } })
    const one = await started()
    expect(within(one).getByRole('heading', { level: 3 })).toHaveTextContent(title)
    expect(one).toHaveTextContent(`The recovery can be finished from ${time}.`)
    expect(one).toHaveTextContent(until)
    expect(within(one).getByText('agency root-cancel-recovery --org acme')).toBeInTheDocument()
    expect(one.compareDocumentPosition(screen.getByRole('region', { name: 'Recovery key of Acme' })) & Node.DOCUMENT_POSITION_FOLLOWING).not.toBe(0)
  })

  it('has the fingerprint of the new root key, and that the words change too, behind a mark', async () => {
    await openPage({ recoveryKeys: MADE, recoveries: { acme: { takesEffectAt: AT, newRootKey: 'b7c8d9e0f1a2', replacesRecoveryKey: true } } })
    const mark = within(await started()).getByRole('button', { name: 'What was started' })
    expect(document.getElementById(mark.getAttribute('aria-controls') ?? '')).toHaveTextContent('New root key: b7c8d9e0f1a2It also replaces the recovery key.')
  })

  it.each([['none', {}], ['one that is not a time', { takesEffectAt: 'soon' }]])('names no time where the node gave %s', async (_what, recovery) => {
    await openPage({ recoveryKeys: MADE, recoveries: { acme: recovery } })
    const one = await started()
    expect(one).toHaveTextContent('The recovery key was used.')
    expect(one).not.toHaveTextContent(/soon|can be finished/)
  })
})
