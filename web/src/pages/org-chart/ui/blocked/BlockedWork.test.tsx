import { render, screen } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import type { WorkItem } from '@/api/teamview'
import { I18nProvider } from '@/i18n'
import { BlockedWork } from './BlockedWork'
import type { BlockedRow } from './blockedOf'

const blocked = (ref: string, change: Partial<WorkItem> = {}, label = 'App'): BlockedRow => {
  const item: WorkItem = { ref, title: `Title ${ref}`, status: 'next', blocked: { reason: 'needsDecision', since: '2026-12-01' }, ...change }
  return { org: 'acme', team: label.toLowerCase(), label, item, blocked: item.blocked ?? { reason: 'needsDecision', since: '2026-12-01' } }
}
const show = (rows: readonly BlockedRow[], locale: 'en' | 'ja' = 'en') => render(<I18nProvider initial={locale}><BlockedWork rows={rows} /></I18nProvider>)

describe('the blocked work of a unit', () => {
  it('draws nothing when nothing is blocked', () => {
    const { container } = show([])
    expect(container).toBeEmptyDOMElement()
  })

  it('says for each row what it is, who holds it, in which team, why it cannot move and since when', () => {
    show([blocked('app#1', { assignee: 'backend', blocked: { reason: 'external', since: '2026-12-01' } }), blocked('app#2', {}, 'Web')])
    expect(screen.getByRole('list', { name: 'Blocked work' })).toBeInTheDocument()
    expect(screen.getByText('Title app#1')).toBeInTheDocument()
    expect(screen.getByRole('button', { name: 'backend' })).toHaveAttribute('aria-haspopup', 'dialog')
    expect(screen.getByText(/· App · Waiting on an outside party since Dec 1/)).toBeInTheDocument()
    expect(screen.getByText(/Unassigned · Web · Needs a decision since Dec 1/)).toBeInTheDocument()
  })

  it('draws a face for the one who holds the work, and an empty place where no one does', () => {
    const { container } = show([blocked('app#1', { assignee: 'backend' }), blocked('app#2')])
    const [held, open] = container.querySelectorAll('li')
    expect(held?.querySelector('.face')).not.toBeNull()
    expect(held?.querySelector('.seat-circle')).toBeNull()
    expect(open?.querySelector('.face')).toBeNull()
    expect(open?.querySelector('.seat-circle')).not.toBeNull()
  })

  it('shows eight rows and folds the rest behind a button that says how many', async () => {
    show(Array.from({ length: 11 }, (_, index) => blocked(`app#${index}`)))
    expect(screen.getAllByRole('listitem')).toHaveLength(8)
    await userEvent.click(screen.getByRole('button', { name: 'Show 3 more' }))
    expect(screen.getAllByRole('listitem')).toHaveLength(11)
    expect(screen.queryByRole('button')).toBeNull()
  })

  it('says it in Japanese', () => {
    show([blocked('app#1', { blocked: { reason: 'waitingOnPrevious', since: '2026-12-01' } })], 'ja')
    expect(screen.getByRole('list', { name: '止まっている仕事' })).toBeInTheDocument()
    expect(screen.getByText(/先行する仕事待ち/)).toBeInTheDocument()
  })
})
