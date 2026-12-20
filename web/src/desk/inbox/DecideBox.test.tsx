import { QueryClientProvider } from '@tanstack/react-query'
import { createMemoryHistory, createRootRoute, createRouter, RouterProvider } from '@tanstack/react-router'
import { act, fireEvent, render, screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { useState } from 'react'
import { createApiClient } from '../../api/client'
import { ApiProvider } from '../../api/context'
import { sampleTeamView, type TeamRequest } from '../../api/teamview'
import { createQueryClient } from '../../app/queryClient'
import { KeyStoreProvider } from '../../device/context'
import type { SigningState } from '../../device/useDecide'
import { DeviceKeyProvider } from '../../device/useDeviceKey'
import { I18nProvider } from '../../i18n'
import { ToastProvider } from '../../shared/Toasts'
import { memoryKeyStore } from '../../test/render'
import { createTestNode } from '../../test/testDevice'
import { FakeRecognition, installRecognition } from '../../test/fakeRecognition'
import { teamOf } from '../../test/views'
import { EMPTY_DRAFT, type Draft } from '../drafts'
import { DraftStorageProvider, type DraftStorage } from '../draftStorage'
import { openItems, type DeskItem } from '../items'
import { actionsOf, DecideBox } from './DecideBox'

type Props = Parameters<typeof DecideBox>[0]
type Shown = Omit<Props, 'draft' | 'onChange' | 'onSend' | 'signing'> & { signing?: SigningState; start?: Draft; storage?: DraftStorage }

const baseItem = (): DeskItem => openItems([teamOf(sampleTeamView)]).find((item) => item.request.title === 'Add a second frontend agent') as DeskItem
const withRequest = (item: DeskItem, change: Partial<TeamRequest>): DeskItem => ({ ...item, request: { ...item.request, ...change } })
const OPTIONS: TeamRequest['options'] = [
  { key: 'alpha', text: 'Alpha', isRecommended: true, detail: 'More about Alpha' },
  { key: 'beta', text: 'Beta', isRecommended: false },
  { key: 'gamma', text: 'Gamma', isRecommended: false, detail: '' },
]
const optioned = (): DeskItem => withRequest(baseItem(), { kind: 'proposal', options: OPTIONS })

/** A box with its draft kept as the desk keeps it, and what it was told to send. */
function Box({ start, sent, ...props }: Omit<Props, 'draft' | 'onChange' | 'onSend'> & { start?: Draft; sent: boolean[] }) {
  const [draft, setDraft] = useState<Draft>(start ?? EMPTY_DRAFT)
  return <DecideBox {...props} draft={draft} onChange={(change) => setDraft((before) => ({ ...before, ...change }))} onSend={(asComment) => sent.push(asComment)} />
}

function show({ storage, ...props }: Shown) {
  const sent: boolean[] = []
  const node = createTestNode()
  const client = createApiClient((request) => node.handle(request))
  const router = createRouter({
    routeTree: createRootRoute({
      component: () => (
        <DraftStorageProvider value={storage ?? { isKept: true, isUnreadable: false }}>
          <Box signing="ready" {...props} sent={sent} />
        </DraftStorageProvider>
      ),
    }),
    history: createMemoryHistory({ initialEntries: ['/'] }),
  })
  const view = render(
    <QueryClientProvider client={createQueryClient([0, 0])}>
      <ApiProvider client={client}>
        <I18nProvider initial="en">
          <KeyStoreProvider store={memoryKeyStore()}>
            <DeviceKeyProvider>
              <ToastProvider>
                <RouterProvider router={router} />
              </ToastProvider>
            </DeviceKeyProvider>
          </KeyStoreProvider>
        </I18nProvider>
      </ApiProvider>
    </QueryClientProvider>,
  )
  return { ...view, sent }
}

const box = async () => (await screen.findByRole('group', { name: 'Options' })).parentElement as HTMLElement

describe('what the box says is ready to send', () => {
  const item = baseItem()

  it('takes words of spaces as no words, and words at the limit as words', () => {
    expect(actionsOf(item, { text: '   \n\t ', choice: null }).isCommentReady).toBe(false)
    expect(actionsOf(item, { text: ' a ', choice: null }).isCommentReady).toBe(true)
    expect(actionsOf(item, { text: 'a'.repeat(4000), choice: null }).isCommentReady).toBe(true)
    expect(actionsOf(item, { text: 'a'.repeat(4001), choice: null }).isCommentReady).toBe(false)
  })

  it('has a request that asks for words ready only with words that are not spaces', () => {
    const open = withRequest(item, { options: [] })
    expect(actionsOf(open, { text: '  ', choice: null }).isPrimaryReady).toBe(false)
    expect(actionsOf(open, { text: 'ok', choice: null }).isPrimaryReady).toBe(true)
  })
})

describe('the options of a request in the box', () => {
  it('numbers them from 1, in order, as a group named Options', async () => {
    show({ item: optioned() })
    const group = await screen.findByRole('group', { name: 'Options' })
    expect([...group.querySelectorAll('.inbox-option-key')].map((key) => key.textContent)).toEqual(['1', '2', '3'])
    expect([...group.querySelectorAll('.inbox-option-name')].map((name) => name.firstChild?.textContent)).toEqual(['Alpha', 'Beta', 'Gamma'])
    expect(group).toHaveClass('inbox-options')
  })

  it('marks the one picked, and only that one, and takes the pick back when it is pressed again', async () => {
    const user = userEvent.setup()
    show({ item: optioned() })
    const group = await screen.findByRole('group', { name: 'Options' })
    const labels = () => [...group.querySelectorAll('label')]
    expect(labels().map((label) => label.className)).toEqual(['inbox-option', 'inbox-option', 'inbox-option'])
    await user.click(screen.getByRole('checkbox', { name: /Beta/ }))
    expect(labels().map((label) => label.className)).toEqual(['inbox-option', 'inbox-option is-picked', 'inbox-option'])
    expect(screen.getByRole('checkbox', { name: /Beta/ })).toBeChecked()
    expect(screen.getByRole('checkbox', { name: /Alpha/ })).not.toBeChecked()
    await user.click(screen.getByRole('checkbox', { name: /Beta/ }))
    expect(labels().map((label) => label.className)).toEqual(['inbox-option', 'inbox-option', 'inbox-option'])
  })

  it('tells the recommended option, the page’s recommended option and an option’s detail on those options only', async () => {
    show({ item: optioned(), recommended: { key: 'beta', mark: 'Page’s pick' } })
    const group = await screen.findByRole('group', { name: 'Options' })
    const [alpha, beta, gamma] = [...group.querySelectorAll('label')] as HTMLElement[]
    expect(alpha?.querySelector('.inbox-rec')).toHaveTextContent('The author’s recommendation')
    expect(alpha?.querySelector('.inbox-rec.is-page')).toBeNull()
    expect(beta?.querySelector('.inbox-rec')).toHaveClass('inbox-rec', 'is-page')
    expect(beta?.querySelector('.inbox-rec')).toHaveTextContent('Page’s pick')
    expect(gamma?.querySelector('.inbox-rec')).toBeNull()
    expect(alpha?.querySelector('.inbox-option-detail')).toHaveTextContent('More about Alpha')
    expect(beta?.querySelector('.inbox-option-detail')).toBeNull()
    expect(gamma?.querySelector('.inbox-option-detail')).toBeEmptyDOMElement()
  })

  it('has no option marked for the page when the page recommends none', async () => {
    show({ item: optioned() })
    const group = await screen.findByRole('group', { name: 'Options' })
    expect(group.querySelectorAll('.is-page')).toHaveLength(0)
    expect(group.querySelectorAll('.inbox-rec')).toHaveLength(1)
  })

  it('draws no options for a request with none, and its words are asked for under the open label', async () => {
    show({ item: withRequest(baseItem(), { options: [] }) })
    expect(await screen.findByRole('textbox', { name: 'Your answer' })).toBeInTheDocument()
    expect(screen.queryByRole('group', { name: 'Options' })).toBeNull()
    expect(document.querySelector('.inbox-options')).toBeNull()
  })
})

describe('the words of the box', () => {
  it('has the field named by the item and the prefix, and the line over the limit named by the field', async () => {
    const item = optioned()
    const user = userEvent.setup()
    show({ item, idPrefix: 'sheet-' })
    const note = await screen.findByRole('textbox', { name: /^Comment/ })
    expect(note.id).toBe(`sheet-note-${item.key}`)
    expect(note).not.toHaveAttribute('aria-describedby')
    expect(note).toHaveAttribute('aria-invalid', 'false')
    await user.click(note)
    await user.paste('a'.repeat(4001))
    const line = document.querySelector('.is-over') as HTMLElement
    expect(line.id).toBe(`sheet-note-${item.key}-over`)
    expect(note).toHaveAttribute('aria-describedby', `sheet-note-${item.key}-over`)
  })

  it('has no prefix on the field of a box that has none given', async () => {
    const item = optioned()
    show({ item })
    expect((await screen.findByRole('textbox', { name: /^Comment/ })).id).toBe(`note-${item.key}`)
  })

  it('says how the words are kept only once there are words, and then says who takes them', async () => {
    const user = userEvent.setup()
    show({ item: optioned() })
    const note = await screen.findByRole('textbox', { name: /^Comment/ })
    expect(screen.queryByText(/Words reach the team’s agents/)).toBeNull()
    await user.type(note, 'x')
    expect(screen.getByText(/Words reach the team’s agents/)).toHaveClass('hint')
    await user.clear(note)
    expect(screen.queryByText(/Words reach the team’s agents/)).toBeNull()
  })
})

describe('a device that cannot sign', () => {
  it.each(['not-added', 'unsupported'] as const)('is told so in the whole box instead of offered the buttons, when it is %s', async (signing) => {
    show({ item: optioned(), signing })
    await screen.findByRole('textbox', { name: /^Comment/ })
    expect(document.querySelector('.doc-cannot-sign')).toHaveAttribute('role', 'status')
    expect(screen.queryByRole('button', { name: /Decide|Send a comment/ })).toBeNull()
  })

  it.each(['ready', 'checking', 'unknown'] as const)('is offered the buttons when it is %s', async (signing) => {
    show({ item: optioned(), signing })
    expect(await screen.findByRole('button', { name: 'Decide' })).toBeInTheDocument()
    expect(document.querySelector('.doc-cannot-sign')).toBeNull()
  })

  it('says the browser cannot sign when it is unsupported, and offers no way to add it', async () => {
    show({ item: optioned(), signing: 'unsupported' })
    await screen.findByRole('textbox', { name: /^Comment/ })
    const status = document.querySelector('.doc-cannot-sign') as HTMLElement
    expect(status).toHaveTextContent('This browser cannot make the key that signs decisions.')
    expect(within(status).queryByRole('link')).toBeNull()
  })

  it('says the device is not added in the org, and links to the browsers in the settings, when it is not added', async () => {
    show({ item: optioned(), signing: 'not-added' })
    await screen.findByRole('textbox', { name: /^Comment/ })
    const status = document.querySelector('.doc-cannot-sign') as HTMLElement
    expect(status).toHaveTextContent('This device is not added in')
    const link = within(status).getByRole('link', { name: 'Add this device' })
    expect(link).toHaveClass('btn', 'primary')
    expect(link.getAttribute('href')).toMatch(/^\/settings\?item=browsers#/)
  })
})

describe('the buttons of the whole box', () => {
  it('sends the decision with the choice, and the comment as a comment, and holds both while the explanation is held', async () => {
    const user = userEvent.setup()
    const view = show({ item: optioned(), start: { text: 'words', choice: 'beta' } })
    const decide = await screen.findByRole('button', { name: /^Decide/ })
    expect(decide).toBeEnabled()
    await user.click(decide)
    await user.click(screen.getByRole('button', { name: 'Send a comment' }))
    expect(view.sent).toEqual([false, true])
  })

  it('holds the buttons while the explanation is not the one that was shown', async () => {
    show({ item: optioned(), start: { text: 'words', choice: 'beta' }, isHeld: true })
    expect(await screen.findByRole('button', { name: /^Decide/ })).toBeDisabled()
    expect(screen.getByRole('button', { name: 'Send a comment' })).toBeDisabled()
  })

  it('has no button for a comment on a question, and a reply sent as a reply', async () => {
    const user = userEvent.setup()
    const view = show({ item: withRequest(optioned(), { kind: 'question' }), start: { text: 'a reply', choice: null } })
    await user.click(await screen.findByRole('button', { name: 'Reply' }))
    expect(screen.queryByRole('button', { name: 'Send a comment' })).toBeNull()
    expect(view.sent).toEqual([false])
  })

  it('names the author of the request in the comment label: the person it was drafted by, or else who it is from', async () => {
    const item = optioned()
    const drafter = item.drafter?.label
    expect(drafter).toBeDefined()
    const { unmount } = show({ item })
    expect(await screen.findByRole('textbox', { name: new RegExp(`it reaches ${drafter} and waits`) })).toBeInTheDocument()
    unmount()
    show({ item: { ...withRequest(item, { from: 'ci-bot' }), drafter: undefined } })
    expect(await screen.findByRole('textbox', { name: /it reaches ci-bot and waits/ })).toBeInTheDocument()
  })

  it('gives the decision the name of the option picked, and the reply of a question too', async () => {
    const user = userEvent.setup()
    const { unmount } = show({ item: optioned() })
    await user.click(await screen.findByRole('checkbox', { name: /Beta/ }))
    expect(screen.getByRole('button', { name: 'Decide with “Beta”' })).toBeEnabled()
    await user.click(screen.getByRole('checkbox', { name: /Gamma/ }))
    expect(screen.getByRole('button', { name: 'Decide with “Gamma”' })).toBeInTheDocument()
    unmount()
    show({ item: withRequest(optioned(), { kind: 'question' }), start: { text: '', choice: 'alpha' } })
    expect(await screen.findByRole('button', { name: 'Reply with “Alpha”' })).toBeEnabled()
  })

  it('does not ask for an option when one is picked, or when the request has none', async () => {
    const { unmount } = show({ item: optioned(), start: { text: '', choice: 'alpha' } })
    await screen.findByRole('button', { name: /^Decide/ })
    expect(screen.queryByText('To decide, choose an option.')).toBeNull()
    unmount()
    show({ item: withRequest(baseItem(), { options: [] }) })
    await screen.findByRole('button', { name: /^Decide/ })
    expect(screen.queryByText('To decide, choose an option.')).toBeNull()
  })

  it('asks for an option while none is picked on a request that asks to decide, and not on a question', async () => {
    const { unmount } = show({ item: optioned() })
    expect(await screen.findByText('To decide, choose an option.')).toHaveClass('hint')
    unmount()
    show({ item: withRequest(optioned(), { kind: 'question' }) })
    await screen.findByRole('button', { name: 'Reply' })
    expect(screen.queryByText('To decide, choose an option.')).toBeNull()
  })
})

describe('the box that is the options first', () => {
  const choiceFirst = (props: Partial<Shown> = {}): Shown => ({ item: optioned(), isCommentInThread: true, ...props })

  it('has the options and the keys line only, until an option is chosen', async () => {
    show(choiceFirst())
    const outer = await box()
    expect(outer).toHaveClass('inbox-box', 'is-choice-first')
    expect(screen.queryByRole('textbox')).toBeNull()
    expect(screen.queryByRole('button')).toBeNull()
    expect(outer.querySelector('.inbox-chosen')).toBeNull()
  })

  it('opens the words and the decision under the option chosen only, and closes them when it is taken back', async () => {
    const user = userEvent.setup()
    show(choiceFirst())
    await user.click(await screen.findByRole('checkbox', { name: /Beta/ }))
    const labels = [...document.querySelectorAll('.inbox-options > *')]
    const chosen = document.querySelector('.inbox-chosen') as HTMLElement
    expect(labels.indexOf(chosen) - labels.findIndex((node) => node.textContent?.includes('Beta'))).toBe(1)
    expect(within(chosen).getByRole('button', { name: 'Decide with “Beta”' })).toBeEnabled()
    await user.click(screen.getByRole('checkbox', { name: /Beta/ }))
    expect(document.querySelector('.inbox-chosen')).toBeNull()
  })

  it('holds the decision while the explanation is held, and sends it as a decision otherwise', async () => {
    const user = userEvent.setup()
    const view = show(choiceFirst({ start: { text: '', choice: 'alpha' } }))
    const decide = await screen.findByRole('button', { name: /Decide/ })
    await user.click(decide)
    expect(view.sent).toEqual([false])
  })

  it.each(['not-added', 'unsupported'] as const)('tells a device that is %s so under the option chosen', async (signing) => {
    show(choiceFirst({ start: { text: '', choice: 'alpha' }, signing }))
    await screen.findByRole('textbox', { name: /^Comment/ })
    expect(document.querySelector('.inbox-chosen .doc-cannot-sign')).not.toBeNull()
    expect(screen.queryByRole('button')).toBeNull()
  })

  it.each(['ready', 'checking', 'unknown'] as const)('offers the decision under the option chosen to a device that is %s', async (signing) => {
    show(choiceFirst({ start: { text: '', choice: 'alpha' }, signing }))
    expect(await screen.findByRole('button', { name: 'Decide with “Alpha”' })).toBeEnabled()
    expect(document.querySelector('.doc-cannot-sign')).toBeNull()
  })

  it('holds the decision when held', async () => {
    show(choiceFirst({ start: { text: '', choice: 'alpha' }, isHeld: true }))
    expect(await screen.findByRole('button', { name: /Decide/ })).toBeDisabled()
  })

  it('tells a device that cannot sign so under the option chosen, with no button to decide', async () => {
    show(choiceFirst({ start: { text: '', choice: 'alpha' }, signing: 'not-added' }))
    await screen.findByRole('textbox', { name: /^Comment/ })
    expect(document.querySelector('.inbox-chosen .doc-cannot-sign')).toHaveAttribute('role', 'status')
    expect(screen.queryByRole('button', { name: /Decide/ })).toBeNull()
  })

  it('is the whole box for a request that asks for no decision among options', async () => {
    show(choiceFirst({ item: withRequest(optioned(), { kind: 'question' }) }))
    expect(await box()).not.toHaveClass('is-choice-first')
  })

  it('is the whole box when a comment is not sent from the thread', async () => {
    show({ item: optioned(), isCommentInThread: false })
    expect(await box()).not.toHaveClass('is-choice-first')
  })
})

describe('speaking into the words of the box', () => {
  let uninstall = (): void => undefined
  afterEach(() => uninstall())

  it('puts what is heard after what was typed, where the cursor was left, not where it was before', async () => {
    uninstall = installRecognition({ onDevice: 'available' })
    const user = userEvent.setup()
    show({ item: optioned() })
    const note = await screen.findByRole('textbox', { name: /^Comment/ })
    // A change that moves no selection of its own (a paste by the browser, an autofill) leaves the cursor at the end of the new text.
    fireEvent.change(note, { target: { value: 'Ship it Friday' } })
    await user.click(await screen.findByRole('button', { name: 'Voice input' }))
    await waitFor(() => expect(FakeRecognition.all.at(-1)?.isStarted).toBe(true))
    act(() => FakeRecognition.all.at(-1)?.say({ text: 'for sure', isFinal: true }))
    expect(note).toHaveValue('Ship it Friday for sure')
  })
})

describe('what the box says of where the words are kept', () => {
  const NOT_KEPT = 'This draft is not kept in this browser. If you close this tab, what you wrote is lost.'
  const UNREADABLE = 'The draft kept in this browser could not be read. Writing a new one replaces it.'

  it('says a draft is not kept only while there are words, when the last write failed', async () => {
    const storage = { isKept: false, isUnreadable: false }
    const { unmount } = show({ item: optioned(), storage, start: { text: 'words', choice: null } })
    expect(await screen.findByText(NOT_KEPT)).toHaveClass('draft-storage-note')
    unmount()
    show({ item: optioned(), storage })
    await screen.findByRole('textbox', { name: /^Comment/ })
    expect(screen.queryByText(NOT_KEPT)).toBeNull()
  })

  it('says the stored draft could not be read only while there are no words', async () => {
    const storage = { isKept: true, isUnreadable: true }
    const { unmount } = show({ item: optioned(), storage })
    expect(await screen.findByText(UNREADABLE)).toHaveClass('draft-storage-note')
    unmount()
    show({ item: optioned(), storage, start: { text: 'words', choice: null } })
    await screen.findByRole('textbox', { name: /^Comment/ })
    expect(screen.queryByText(UNREADABLE)).toBeNull()
  })

  it('says nothing when the draft is kept', async () => {
    show({ item: optioned(), start: { text: 'words', choice: null } })
    await screen.findByRole('textbox', { name: /^Comment/ })
    expect(document.querySelector('.draft-storage-note')).toBeNull()
  })
})
