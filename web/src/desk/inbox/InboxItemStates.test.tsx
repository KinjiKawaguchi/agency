import { QueryClientProvider } from '@tanstack/react-query'
import { act, render, screen, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { createApiClient } from '../../api/client'
import { ApiProvider } from '../../api/context'
import type { Me } from '../../api/clientApi'
import { sampleTeamView } from '../../api/teamview'
import { createQueryClient } from '../../api/queryClient'
import { ToastProvider } from '../../shared/Toasts'
import { I18nProvider } from '../../i18n'
import { teamOf } from '../../test/views'
import { EMPTY_DRAFT, type Draft } from '../drafts'
import { openItems, type DeskItem } from '../items'
import { NO_CONDITIONS } from './conditions'
import { InboxItem } from './InboxItem'

// One open request drawn on its own, with what the page gives it: the title that names it, the line for a request that waits for someone else, and the box that opens over the posts.

const PROPOSAL = 'Add a second frontend agent'
const PENDING = 'Drop support for the old export format?'

const ME = { account: { id: 'owner', label: 'Alice', fingerprint: 'a1b2c3d4e5f6' }, orgs: [], funding: [] } as unknown as Me

const itemFor = (title: string): DeskItem => openItems([teamOf(sampleTeamView)]).find((item) => item.request.title === title) as DeskItem

type Watcher = { callback: IntersectionObserverCallback; target: Element | undefined }
const watchers: Watcher[] = []

/** A browser that says, when the test tells it to, that the box to decide is out of view. */
function stubIntersectionObserver(): void {
  watchers.length = 0
  class Stub {
    private readonly watcher: Watcher
    constructor(callback: IntersectionObserverCallback) {
      this.watcher = { callback, target: undefined }
      watchers.push(this.watcher)
    }
    observe(target: Element): void {
      this.watcher.target = target
    }
    disconnect(): void {}
    unobserve(): void {}
    takeRecords(): IntersectionObserverEntry[] {
      return []
    }
  }
  Object.defineProperty(window, 'IntersectionObserver', { value: Stub, configurable: true })
}

const setBoxInView = (isInView: boolean): void => {
  for (const { callback, target } of watchers) if (target?.classList.contains('inbox-act')) act(() => callback([{ isIntersecting: isInView, intersectionRatio: isInView ? 1 : 0, target } as IntersectionObserverEntry], {} as IntersectionObserver))
}

afterEach(() => Reflect.deleteProperty(window, 'IntersectionObserver'))

const client = createApiClient(() => new Promise<Response>(() => undefined))

function open(item: DeskItem, change: { draft?: Draft; isHeld?: boolean; onSend?: (asComment: boolean) => void } = {}) {
  return (
    <QueryClientProvider client={createQueryClient([0, 0])}>
      <ApiProvider client={client}>
        <I18nProvider initial="en">
          <ToastProvider>
          <InboxItem
            me={ME}
            item={item}
            draft={change.draft ?? EMPTY_DRAFT}
            signing="ready"
            conditions={NO_CONDITIONS}
            onConditionsChange={() => undefined}
            onChange={() => undefined}
            onSend={change.onSend ?? (() => undefined)}
            isHeld={change.isHeld ?? false}
            onReadExplanation={() => undefined}
          />
          </ToastProvider>
        </I18nProvider>
      </ApiProvider>
    </QueryClientProvider>
  )
}

describe('an open request', () => {
  it('is named by its title', () => {
    render(open(itemFor(PROPOSAL)))
    expect(screen.getByRole('article', { name: PROPOSAL })).toBeInTheDocument()
  })

  it('has the box to decide when it waits for the viewer, and not the line of who it waits for', () => {
    render(open(itemFor(PROPOSAL)))
    expect(document.querySelector('.inbox-act')).not.toBeNull()
    expect(document.querySelector('.inbox-others')).toBeNull()
  })

  it('says whom a request waits for when it waits for someone else, and has no box to decide', () => {
    const item = { ...itemFor(PENDING), isMine: false, decider: { ...(itemFor(PROPOSAL).decider as NonNullable<DeskItem['decider']>), label: 'Dana' } }
    render(open(item))
    expect(document.querySelector('.inbox-others')).toHaveTextContent('Waiting for Dana’s reply. You can read it, but not answer it.')
    expect(document.querySelector('.inbox-act')).toBeNull()
  })

  it('says that it waits for another member when no one is named', () => {
    const pending = itemFor(PENDING)
    const item: DeskItem = { ...pending, isMine: false, decider: undefined, request: { ...pending.request, to: undefined } }
    render(open(item))
    expect(document.querySelector('.inbox-others')).toHaveTextContent('Waiting for another member’s reply. You can read it, but not answer it.')
  })
})

describe('the box that opens over the posts', () => {
  const picked: Draft = { text: '', choice: 'approve' }

  it('opens from the bar, decides with what is picked, and closes as it sends', async () => {
    stubIntersectionObserver()
    const user = userEvent.setup()
    const sent: boolean[] = []
    render(open(itemFor(PROPOSAL), { draft: picked, onSend: (asComment) => void sent.push(asComment) }))
    expect(screen.queryByRole('dialog')).toBeNull()
    setBoxInView(false)
    await user.click(within(await screen.findByRole('group', { name: 'Decide or comment' })).getByRole('button', { name: 'Comment' }))
    const sheet = await screen.findByRole('dialog')
    await user.click(within(sheet).getByRole('button', { name: 'Decide with “Approve”' }))
    expect(sent).toEqual([false])
    expect(screen.queryByRole('dialog')).toBeNull()
  })

  it('closes as a comment is sent from it', async () => {
    stubIntersectionObserver()
    const user = userEvent.setup()
    const sent: boolean[] = []
    render(open(itemFor(PROPOSAL), { draft: { text: 'A note.', choice: null }, onSend: (asComment) => void sent.push(asComment) }))
    setBoxInView(false)
    await user.click(await screen.findByRole('button', { name: 'Decide or comment' }))
    await user.click(within(await screen.findByRole('dialog')).getByRole('button', { name: 'Send a comment' }))
    expect(sent).toEqual([true])
    expect(screen.queryByRole('dialog')).toBeNull()
  })

  it('stays open while the request is rewritten under it, and closes when its explanation is replaced', async () => {
    stubIntersectionObserver()
    const user = userEvent.setup()
    const item = itemFor(PROPOSAL)
    const view = render(open(item, { draft: picked }))
    setBoxInView(false)
    await user.click(within(await screen.findByRole('group', { name: 'Decide or comment' })).getByRole('button', { name: 'Comment' }))
    await screen.findByRole('dialog')
    view.rerender(open(item, { draft: { text: 'more', choice: 'approve' } }))
    expect(screen.getByRole('dialog')).toBeInTheDocument()
    view.rerender(open(item, { draft: picked, isHeld: true }))
    expect(screen.queryByRole('dialog')).toBeNull()
  })

  it('is not offered for a request that waits for someone else', () => {
    stubIntersectionObserver()
    render(open({ ...itemFor(PENDING), isMine: false }))
    setBoxInView(false)
    expect(screen.queryByRole('group', { name: 'Decide or comment' })).toBeNull()
  })
})
