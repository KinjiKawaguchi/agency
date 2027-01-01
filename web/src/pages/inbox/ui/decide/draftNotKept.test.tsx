import { fireEvent, screen, waitFor } from '@testing-library/react'
import { openComments } from '@/test/inboxMenus'
import { renderApp } from '@/test/render'
import { createTestNode } from '@/test/testDevice'
import { warmInbox } from '@/test/warmPages'
import { PROPOSAL_OPEN } from '@/test/views'

beforeAll(() => warmInbox())

// A draft is kept in the tab's session storage so that a reload keeps what was written. When the write fails the draft is in memory only and a reload would lose it, so the
// field says so, quietly, while it holds text: nothing is said while storage works or the field is empty, and sending is never held back by it.
const NOT_KEPT_EN = 'This draft is not kept in this browser. If you close this tab, what you wrote is lost.'
const NOT_KEPT_JA = '下書きをこのブラウザに残せていません。このタブを閉じると、書いた内容は消えます。'
const DRAFTS_KEY = 'agency.drafts.alice'

/** Session storage that refuses to write the drafts while `failing.on` is set, and keeps everything else (the outbox is in local storage, other keys are not drafts). */
function storageThatFails() {
  const failing = { on: true }
  const real = Storage.prototype.setItem
  const spy = vi.spyOn(Storage.prototype, 'setItem').mockImplementation(function (this: Storage, key: string, value: string) {
    if (key === DRAFTS_KEY && failing.on) throw new DOMException('The quota has been exceeded.', 'QuotaExceededError')
    real.call(this, key, value)
  })
  return { failing, restore: () => spy.mockRestore() }
}

afterEach(() => vi.restoreAllMocks())

describe.each([
  { name: 'the comment box of a request', path: PROPOSAL_OPEN, field: async () => (await openComments()).getByRole('textbox', { name: 'Comment' }), send: () => screen.getByRole('button', { name: 'Send a comment' }) },
  { name: 'the talk composer', path: '/talk/acme/app/lead', field: () => screen.findByRole('textbox', { name: 'Message to Lead' }), send: () => screen.getByRole('button', { name: /^Send \(/ }) },
])('a draft that cannot be kept, in $name', ({ path, field, send }) => {
  const english = path === PROPOSAL_OPEN ? 'Browser storage is unavailable. If you close this tab, what you wrote is lost.' : NOT_KEPT_EN
  const japanese = path === PROPOSAL_OPEN ? 'このブラウザの保存領域が使えません。このタブを閉じると、書いた内容が消えます。' : NOT_KEPT_JA
  const open = () => renderApp({ path, node: createTestNode({ conversations: true }), enrolled: true })

  it('says so by the field while it holds text and the last write failed, and not while it is empty', async () => {
    const storage = storageThatFails()
    open()
    const box = await field()
    expect(screen.queryByText(english)).not.toBeInTheDocument()
    fireEvent.change(box, { target: { value: 'Start next week.' } })
    const line = await screen.findByText(english)
    if (path === PROPOSAL_OPEN) expect(line.closest('[role="status"]')).toHaveClass('draft-storage-note')
    else expect(line.closest('[role="status"]')).toHaveTextContent('Closing this tab will lose your draft')
    fireEvent.change(box, { target: { value: '' } })
    await waitFor(() => expect(screen.queryByText(english)).not.toBeInTheDocument())
    storage.restore()
  })

  it('takes the line away at the next write that works, and says nothing while storage works', async () => {
    const storage = storageThatFails()
    open()
    const box = await field()
    fireEvent.change(box, { target: { value: 'Start' } })
    await screen.findByText(english)
    storage.failing.on = false
    fireEvent.change(box, { target: { value: 'Start next week.' } })
    await waitFor(() => expect(screen.queryByText(english)).not.toBeInTheDocument())
    expect(window.sessionStorage.getItem(DRAFTS_KEY)).toContain('Start next week.')
    storage.restore()
  })

  it('does not hold sending back: the button is on with the line shown, as it is without it', async () => {
    const storage = storageThatFails()
    open()
    const box = await field()
    fireEvent.change(box, { target: { value: 'Start next week.' } })
    await screen.findByText(english)
    expect(send()).toBeEnabled()
    storage.restore()
  })

  it('says it in Japanese', async () => {
    const storage = storageThatFails()
    renderApp({ path, node: createTestNode({ conversations: true }), enrolled: true, locale: 'ja' })
    const box = path === PROPOSAL_OPEN ? (await openComments()).getByRole('textbox', { name: 'コメント' }) : await screen.findByRole('textbox', { name: /へのメッセージ$/ })
    fireEvent.change(box, { target: { value: 'はい' } })
    const line = await screen.findByText(japanese)
    if (path === PROPOSAL_OPEN) expect(line.closest('[role="status"]')).toHaveClass('draft-storage-note')
    else expect(line.closest('[role="status"]')).toHaveTextContent('タブを閉じると下書きが消えます')
    storage.restore()
  })
})
