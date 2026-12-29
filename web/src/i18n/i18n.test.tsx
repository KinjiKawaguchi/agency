import { screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { openComments } from '../test/inboxMenus'
import { renderApp } from '../test/render'
import { warmInbox } from '../test/warmPages'
import { en } from './en'
import { createFormatters } from './format'
import { ja } from './ja'
import { PROPOSAL_OPEN } from '@/test/views'

/** Dotted paths of every leaf in a catalog, with the kind of leaf: text, function, or pair. */
function leaves(value: unknown, path = ''): string[] {
  // A language that does not word a thing has none of it: English shows the node's own English for the kinds of held change beyond the four it words (`rootChanges.held`, agency#3829).
  if (value === undefined) return []
  if (typeof value === 'string') return [`${path}:text`]
  if (typeof value === 'function') return [`${path}:function`]
  if (Array.isArray(value)) return [`${path}:pair`]
  return Object.entries(value as Record<string, unknown>).flatMap(([key, child]) => leaves(child, path === '' ? key : `${path}.${key}`))
}

describe('message catalogs', () => {
  it('give the same keys, of the same kind, in every locale', () => {
    const withoutHeldWords = (paths: string[]) => paths.filter((path) => !path.startsWith('rootChanges.held.'))
    expect(withoutHeldWords(leaves(ja))).toEqual(withoutHeldWords(leaves(en)))
  })

  it('have no empty text', () => {
    const empty = (catalog: unknown, path = ''): string[] =>
      catalog === undefined
        ? []
        : typeof catalog === 'string'
        ? catalog === '' ? [path] : []
        : typeof catalog === 'function' || Array.isArray(catalog)
          ? []
          : Object.entries(catalog as Record<string, unknown>).flatMap(([key, child]) => empty(child, `${path}.${key}`))
    expect([...empty(en), ...empty(ja)]).toEqual([])
  })
})

describe('formatters', () => {
  const now = Date.parse('2026-01-10T12:00:00Z')

  it('writes how long ago in the fewest words, in the locale, for a row with no room for a sentence', () => {
    const en = createFormatters('en', () => now)
    const ja = createFormatters('ja', () => now)
    const ago = (minutes: number): string => new Date(now - minutes * 60_000).toISOString()
    expect(en.short(ago(0.5), 'now')).toBe('now')
    expect(en.short(ago(20), 'now')).toBe('20 min')
    expect(ja.short(ago(20), 'いま')).toBe('20 分')
    expect(en.short(ago(180), 'now')).toBe('3 hr')
    expect(ja.short(ago(180), 'いま')).toBe('3 時間')
    expect(en.short(ago(60 * 24 * 5), 'now')).toBe('5 days')
    expect(ja.short(ago(60 * 24 * 5), 'いま')).toBe('5 日')
  })

  it('writes relative times in the locale', () => {
    expect(createFormatters('en', () => now).relative('2026-01-10T09:00:00Z', 'just now')).toBe('3 hours ago')
    expect(createFormatters('ja', () => now).relative('2026-01-10T09:00:00Z', 'たった今')).toBe('3 時間前')
  })

  it('says "just now" under a minute', () => {
    expect(createFormatters('en', () => now).relative('2026-01-10T11:59:40Z', 'just now')).toBe('just now')
  })
})

describe('locale', () => {
  beforeAll(() => warmInbox())

  it('shows Japanese when asked and switches back from the settings', async () => {
    const user = userEvent.setup()
    renderApp({ locale: 'ja' })
    expect(await screen.findByRole('region', { name: 'インボックス' })).toBeInTheDocument()
    expect(await screen.findByRole('heading', { level: 2, name: /返信が必要/ })).toBeInTheDocument()
    expect(screen.getByRole('heading', { level: 1 })).toHaveTextContent('インボックス')
    expect(document.documentElement.lang).toBe('ja')
    await user.click(screen.getByRole('link', { name: /^設定/ }))
    await user.click(within(await screen.findByRole('group', { name: '言語' })).getByRole('button', { name: 'English' }))
    expect(await screen.findByRole('heading', { level: 1, name: 'Settings' })).toBeInTheDocument()
    expect(document.documentElement.lang).toBe('en')
    expect(window.localStorage.getItem('agency.locale')).toBe('en')
  })

  it('labels the options in Japanese too', async () => {
    renderApp({ path: PROPOSAL_OPEN, locale: 'ja' })
    const group = within((await screen.findByRole('heading', { level: 2, name: /返信が必要/ })).closest('section') as HTMLElement)
    expect(group.getByRole('listbox', { name: '返信が必要' })).toBeInTheDocument()
    expect(await screen.findByRole('button', { name: '決める' })).toBeInTheDocument()
  })

  it('says a comment is a comment in Japanese, on the button, and sends it as one', async () => {
    const user = userEvent.setup()
    const { node } = renderApp({ path: PROPOSAL_OPEN, locale: 'ja' })
    await user.type((await openComments()).getByLabelText(/^コメント/), '十二月からにできませんか。')
    await user.click(screen.getByRole('button', { name: 'コメントを送る' }))
    await waitFor(() => expect(node.decisions()).toHaveLength(1))
    expect(node.decisions()[0]).toMatchObject({ text: '十二月からにできませんか。' })
    expect(node.decisions()[0]).not.toHaveProperty('choice')
  })
})
