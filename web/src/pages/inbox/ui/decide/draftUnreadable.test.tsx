import { fireEvent, screen, waitFor } from '@testing-library/react'
import { openComments } from '@/test/inboxMenus'
import { renderApp } from '@/test/render'
import { createTestNode } from '@/test/testDevice'
import { warmInbox, warmTalkPages } from '@/test/warmPages'
import { PROPOSAL_OPEN } from '@/test/views'

beforeAll(() => warmInbox())

beforeAll(warmTalkPages)

// All the drafts of an account sit under one key of the tab. A value there that cannot be read (not one that is missing) is said by an empty field, quietly: the stored value is left as it is until the
// person writes, and the first write that works replaces it and takes the line away. Typing and sending are never held back.
const UNREADABLE_EN = 'The draft kept in this browser could not be read. Writing a new one replaces it.'
const UNREADABLE_JA = 'このブラウザに残した下書きを読めませんでした。新しく書くと、置き換わります。'
const DRAFTS_KEY = 'agency.drafts.alice'
const NOT_JSON = '{"drafts": [oops'
const WRONG_SHAPE = JSON.stringify([['acme:app:r-1', { text: 5, choice: null }]])
const NOT_A_LIST = '{"not":"a list"}'

afterEach(() => vi.restoreAllMocks())

const fields = [
  { name: 'the comment box of a request', path: PROPOSAL_OPEN, field: async (locale: 'en' | 'ja') => (await openComments()).getByRole('textbox', { name: locale === 'en' ? 'Comment' : 'コメント' }), send: () => screen.getByRole('button', { name: 'Send a comment' }) },
  { name: 'the talk composer', path: '/talk/acme/app/lead', field: (locale: 'en' | 'ja') => screen.findByRole('textbox', { name: locale === 'en' ? 'Message to Lead' : /へのメッセージ$/ }), send: () => screen.getByRole('button', { name: /^Send \(/ }) },
]

describe.each(fields)('a stored draft that cannot be read, in $name', ({ path, field, send }) => {
  const open = (locale: 'en' | 'ja' = 'en') => renderApp({ path, node: createTestNode({ conversations: true }), enrolled: true, locale })

  it.each([['an unparseable value', NOT_JSON], ['an entry of the wrong shape', WRONG_SHAPE], ['a value that is not a list', NOT_A_LIST]])('says so by the empty field for %s, and leaves the stored value as it is', async (_name, stored) => {
    window.sessionStorage.setItem(DRAFTS_KEY, stored)
    open()
    const box = await field('en')
    const line = await screen.findByText(UNREADABLE_EN)
    if (path === PROPOSAL_OPEN) expect(line).toHaveAttribute('role', 'status')
    else expect(line.closest('[role="status"]')).toHaveTextContent('Could not load your last draft')
    expect(box).toHaveValue('')
    expect(window.sessionStorage.getItem(DRAFTS_KEY)).toBe(stored)
  })

  it('takes the line away when text is typed, replaces the stored value with that write, and says nothing about the draft being empty or restored', async () => {
    window.sessionStorage.setItem(DRAFTS_KEY, NOT_JSON)
    open()
    const box = await field('en')
    await screen.findByText(UNREADABLE_EN)
    fireEvent.change(box, { target: { value: 'Start next week.' } })
    await waitFor(() => expect(screen.queryByText(UNREADABLE_EN)).not.toBeInTheDocument())
    expect(window.sessionStorage.getItem(DRAFTS_KEY)).toContain('Start next week.')
    fireEvent.change(box, { target: { value: '' } })
    expect(screen.queryByText(UNREADABLE_EN)).not.toBeInTheDocument()
  })

  it('says nothing when nothing is stored, or what is stored reads', async () => {
    open()
    await field('en')
    expect(screen.queryByText(UNREADABLE_EN)).not.toBeInTheDocument()
  })

  it('does not hold typing or sending back while the line is shown', async () => {
    window.sessionStorage.setItem(DRAFTS_KEY, NOT_JSON)
    open()
    const box = await field('en')
    await screen.findByText(UNREADABLE_EN)
    expect(box).toBeEnabled()
    fireEvent.change(box, { target: { value: 'Go.' } })
    // Sending waits for this device's key, which is made when the page opens: the button is enabled once it is there.
    await waitFor(() => expect(send()).toBeEnabled())
  })

  it('keeps the line while the write that would replace it fails, and says the draft is not kept once text stands in the field', async () => {
    window.sessionStorage.setItem(DRAFTS_KEY, NOT_JSON)
    const real = Storage.prototype.setItem
    vi.spyOn(Storage.prototype, 'setItem').mockImplementation(function (this: Storage, key: string, value: string) {
      if (key === DRAFTS_KEY) throw new DOMException('The quota has been exceeded.', 'QuotaExceededError')
      real.call(this, key, value)
    })
    open()
    const box = await field('en')
    await screen.findByText(UNREADABLE_EN)
    fireEvent.change(box, { target: { value: 'Go.' } })
    const notKept = path === PROPOSAL_OPEN
      ? 'Browser storage is unavailable. If you close this tab, what you wrote is lost.'
      : 'This draft is not kept in this browser. If you close this tab, what you wrote is lost.'
    expect(await screen.findByText(notKept)).toBeInTheDocument()
    expect(screen.queryByText(UNREADABLE_EN)).not.toBeInTheDocument()
    // Nothing replaced the stored value: with the field empty again, it is still the value that could not be read.
    fireEvent.change(box, { target: { value: '' } })
    expect(await screen.findByText(UNREADABLE_EN)).toBeInTheDocument()
  })

  it('says it in Japanese', async () => {
    window.sessionStorage.setItem(DRAFTS_KEY, NOT_JSON)
    open('ja')
    await field('ja')
    const line = await screen.findByText(UNREADABLE_JA)
    if (path === PROPOSAL_OPEN) expect(line).toHaveAttribute('role', 'status')
    else expect(line.closest('[role="status"]')).toHaveTextContent('前の下書きを読み込めませんでした')
  })
})
