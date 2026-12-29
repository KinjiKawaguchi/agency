import { QueryClientProvider } from '@tanstack/react-query'
import { render, screen } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { createApiClient } from '@/api/client'
import { ApiProvider } from '@/api/context'
import type { Me } from '@/api/clientApi'
import { sampleTeamView } from '@/api/teamview'
import { createQueryClient } from '@/api/queryClient'
import { ToastProvider } from '@/shared/Toasts'
import { I18nProvider } from '@/i18n'
import { openDecide } from '@/test/inboxMenus'
import { teamOf } from '@/test/views'
import { EMPTY_DRAFT, type Draft } from '@/entities/draft'
import { openItems, type DeskItem } from '@/entities/request'
import { NO_CONDITIONS } from '../../model/conditions'
import { InboxItem } from './InboxItem'

// One open request drawn on its own, with what the page gives it: the title that names it, the line for a request that waits for someone else, and the menu to decide.

const PROPOSAL = 'Add a second frontend agent'
const PENDING = 'Drop support for the old export format?'

const ME = { account: { id: 'owner', label: 'Alice', fingerprint: 'a1b2c3d4e5f6' }, orgs: [], funding: [] } as unknown as Me

const itemFor = (title: string): DeskItem => openItems([teamOf(sampleTeamView)]).find((item) => item.request.title === title) as DeskItem

const client = createApiClient(() => new Promise<Response>(() => undefined))

function open(item: DeskItem, change: { draft?: Draft; isHeld?: boolean; onSend?: (asComment: boolean) => void } = {}) {
  return (
    <QueryClientProvider client={createQueryClient([0, 0])}>
      <ApiProvider client={client}>
        <I18nProvider initial="en">
          <ToastProvider>
          <InboxItem
            sendPlaces={null}
            onNext={undefined}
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
            whole={{ whole: undefined, toggle: () => undefined, leave: () => undefined }}
          />
          </ToastProvider>
        </I18nProvider>
      </ApiProvider>
    </QueryClientProvider>
  )
}

describe('an open request', () => {
  it('waits for the team to reply before offering to decide a request in talk', () => {
    const item = itemFor(PROPOSAL)
    render(open({ ...item, inTalk: { isUnread: false }, request: { ...item.request, waiting: 'team' } }))
    expect(screen.getByText('Waiting for a reply')).toBeVisible()
    expect(screen.queryByRole('button', { name: 'Decide' })).toBeNull()
    expect(screen.queryByRole('button', { name: 'Put off' })).toBeNull()
  })

  it('is named by its title', () => {
    render(open(itemFor(PROPOSAL)))
    expect(screen.getByRole('article', { name: PROPOSAL })).toBeInTheDocument()
  })

  it('has the button to decide when it waits for the viewer, and not the line of who it waits for', () => {
    render(open(itemFor(PROPOSAL)))
    expect(screen.getByRole('button', { name: 'Decide' })).toHaveAttribute('aria-expanded', 'false')
    expect(document.querySelector('.request-line')).toBeNull()
  })

  it('says whom a request waits for when it waits for someone else, and has no button to decide', () => {
    const item = { ...itemFor(PENDING), isMine: false, decider: { ...(itemFor(PROPOSAL).decider as NonNullable<DeskItem['decider']>), label: 'Dana' } }
    render(open(item))
    expect(document.querySelector('.request-line')).toHaveTextContent(/^Waiting for Dana’s reply$/)
    expect(screen.queryByRole('button', { name: 'Decide' })).toBeNull()
  })

  it('says that it waits for another member when no one is named', () => {
    const pending = itemFor(PENDING)
    const item: DeskItem = { ...pending, isMine: false, decider: undefined, request: { ...pending.request, to: undefined } }
    render(open(item))
    expect(document.querySelector('.request-line')).toHaveTextContent(/^Waiting for another member’s reply$/)
  })
})

describe('the menu to decide', () => {
  const picked: Draft = { text: '', choice: 'approve' }

  it('opens from the head with the focus in it, decides with what is picked, and closes as it sends', async () => {
    const user = userEvent.setup()
    const sent: boolean[] = []
    render(open(itemFor(PROPOSAL), { draft: picked, onSend: (asComment) => void sent.push(asComment) }))
    expect(screen.queryByRole('dialog')).toBeNull()
    const box = await openDecide()
    expect(screen.getByRole('dialog', { name: 'Decide' })).toHaveFocus()
    await user.click(box.getByRole('button', { name: 'Decide with “Approve”' }))
    expect(sent).toEqual([false])
    expect(screen.queryByRole('dialog')).toBeNull()
  })

  it('closes by Escape, which gives the focus back to its button, and by a press outside it', async () => {
    const user = userEvent.setup()
    render(open(itemFor(PROPOSAL)))
    await openDecide()
    await user.keyboard('{Escape}')
    expect(screen.queryByRole('dialog')).toBeNull()
    expect(screen.getByRole('button', { name: 'Decide' })).toHaveFocus()
    await openDecide()
    await user.click(screen.getByRole('heading', { level: 2 }))
    expect(screen.queryByRole('dialog')).toBeNull()
  })

  it('opens when an option is picked with its number, and not when one is taken back', async () => {
    const item = itemFor(PROPOSAL)
    const view = render(open(item, { draft: picked }))
    expect(screen.queryByRole('dialog')).toBeNull()
    view.rerender(open(item))
    expect(screen.queryByRole('dialog')).toBeNull()
    view.rerender(open(item, { draft: picked }))
    expect(await screen.findByRole('dialog', { name: 'Decide' })).toBeInTheDocument()
  })

  it('stays open while what is written changes, and closes when the explanation is replaced', async () => {
    const item = itemFor(PROPOSAL)
    const view = render(open(item, { draft: picked }))
    await openDecide()
    view.rerender(open(item, { draft: { text: 'more', choice: 'approve' } }))
    expect(screen.getByRole('dialog')).toBeInTheDocument()
    view.rerender(open(item, { draft: picked, isHeld: true }))
    expect(screen.queryByRole('dialog')).toBeNull()
    // Opened again, it sends nothing until the explanation is read.
    expect((await openDecide()).getByRole('button', { name: 'Decide with “Approve”' })).toBeDisabled()
  })
})
