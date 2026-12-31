import { render, screen } from '@testing-library/react'
import { I18nProvider } from '@/i18n'
import { InboxPageSkeleton, PHONE } from './InboxSkeleton'

const draw = (selected?: string) =>
  render(
    <I18nProvider initial="en">
      <InboxPageSkeleton selected={selected} />
    </I18nProvider>,
  )
const list = () => document.querySelector<HTMLElement>('.desk-pile')
const item = () => document.querySelector('.inbox-item-shape')
const keep = (hidden: boolean, width: number) => window.localStorage.setItem('agency.sidebar.inbox', JSON.stringify({ hidden, width }))

const onPhone = () =>
  Object.defineProperty(window, 'matchMedia', {
    value: (query: string) => ({ matches: query === PHONE, media: query, addEventListener: () => undefined, removeEventListener: () => undefined }),
    configurable: true,
  })

afterEach(() => {
  Reflect.deleteProperty(window, 'matchMedia')
  window.localStorage.clear()
})

describe('the inbox’s page before it is here', () => {
  it('holds the list, as wide as it was left, beside the open request, and says once that the requests are read', () => {
    keep(false, 300)
    draw('acme:app:r-1')
    expect(list()?.style.width).toBe('300px')
    expect(item()).not.toBeNull()
    // The heading, the controls in the room they will take, none of which can be used yet, and the rows' shapes with no heading of a group.
    expect(screen.getByRole('heading', { level: 1 })).toHaveTextContent('Inbox')
    expect(screen.getByRole('button', { name: 'Filter' })).toBeDisabled()
    expect(screen.getByRole('button', { name: 'Sort' })).toBeDisabled()
    // The heading has no button of its own yet, and the two menus stand after the kinds, as they will.
    expect(document.querySelector('.inbox-head')?.querySelector('button')).toBeNull()
    expect([...(document.querySelector('.inbox-tools')?.children ?? [])].map((one) => one.getAttribute('aria-label') ?? one.textContent)).toEqual(['AllReplySign', 'Filter', 'Sort'])
    expect(document.querySelector('.inbox-search-shape')).toHaveTextContent('Requests, names, teams')
    expect(document.querySelectorAll('.inbox-card-shape')).toHaveLength(4)
    expect(screen.queryByRole('heading', { level: 2 })).not.toBeInTheDocument()
    expect(screen.queryByRole('searchbox')).not.toBeInTheDocument()
    expect(screen.getByRole('status')).toHaveTextContent('Reading the requests.')
  })

  it('uses the kept width when the browser had a folded list', () => {
    keep(true, 300)
    draw('acme:app:r-1')
    expect(list()?.style.width).toBe('300px')
    expect(document.querySelectorAll('.inbox-card-shape')).toHaveLength(4)
    expect(screen.queryByRole('button', { name: 'Show the list' })).not.toBeInTheDocument()
  })

  it('holds the list alone, unfolded and over the whole width, where the address names no request', () => {
    keep(true, 300)
    draw()
    expect(document.querySelector('.desk')?.getAttribute('data-screen')).toBe('alone')
    expect(document.querySelector('.desk')?.hasAttribute('data-list')).toBe(false)
    expect(list()?.style.width).toBe('')
    expect(document.querySelector('.inbox-card-shape')).not.toBeNull()
    expect(item()).toBeNull()
    expect(screen.queryByRole('button', { name: 'Hide the list' })).not.toBeInTheDocument()
    expect(screen.getByRole('status')).toHaveTextContent('Reading the requests.')
  })

  it('holds on a phone the list alone, which does not fold, where the address names no request', () => {
    keep(true, 300)
    onPhone()
    draw()
    expect(document.querySelector('.desk')?.getAttribute('data-screen')).toBe('list')
    expect(document.querySelector('.inbox-card-shape')).not.toBeNull()
    expect(item()).toBeNull()
    expect(screen.queryByRole('button', { name: 'Hide the list' })).not.toBeInTheDocument()
    expect(screen.getByRole('status')).toHaveTextContent('Reading the requests.')
  })

  it('holds on a phone the open request alone where the address names one', () => {
    onPhone()
    draw('acme:app:r-1')
    expect(document.querySelector('.desk')?.getAttribute('data-screen')).toBe('detail')
    expect(list()).toBeNull()
    expect(screen.getByRole('status')).toHaveTextContent('Reading the requests.')
  })
})
