import { render, screen, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import type { ReactNode } from 'react'
import { sampleTeamView, type TeamRequest } from '@/api/teamview'
import { I18nProvider } from '@/i18n'
import { Feed, type FeedItem } from './Feed'

// What the first post draws is FirstPostBody's matter (its own tests); here it is only told what Feed passes to it.
vi.mock('./explanation/FirstPostBody', () => ({
  FirstPostBody: ({ author, isPageApart }: { author: string; isPageApart?: boolean }) => <p data-testid="first-body" data-author={author} data-apart={String(isPageApart)} />,
}))

// The card itself has its own tests; here it is only told whose card a name gets.
vi.mock('../CardOf', () => ({
  CardOf: ({ who, children }: { who?: { member?: string; participant?: string }; children: ReactNode }) => (
    <span data-testid="card" data-member={who?.member} data-participant={who?.participant}>
      {children}
    </span>
  ),
}))

type Thread = NonNullable<TeamRequest['thread']>

const proposal = (): TeamRequest => sampleTeamView.requests.find((request) => request.title === 'Add a second frontend agent') as TeamRequest

function itemOf(thread: Thread | undefined, change: Partial<FeedItem> = {}): FeedItem {
  const { thread: _thread, document: _document, ...rest } = proposal()
  return { key: 'acme:app:r-1', request: thread === undefined ? rest : { ...rest, thread }, drafter: undefined, view: sampleTeamView, ...change }
}

const post = (text: string, change: Partial<Thread[number]> = {}): Thread[number] => ({ from: 'alice', text, at: '2026-11-24T10:00:00Z', ...change })

/** `count` posts, the first the oldest: "post 1" is at the top of the list. */
const posts = (count: number): Thread => Array.from({ length: count }, (_, index) => post(`post ${index + 1}`, { at: `2026-11-24T10:${String(index).padStart(2, '0')}:00Z` }))

const shown = (item: FeedItem, extra: Partial<Omit<Parameters<typeof Feed>[0], 'item'>> = {}) => (
  <I18nProvider initial="en">
    <Feed item={item} viewerId="owner" {...extra} />
  </I18nProvider>
)

const list = () => screen.getByRole('list', { name: 'The explanation and the replies, oldest first' })
const postTexts = () => within(list()).queryAllByText(/^post \d+$/).map((element) => element.textContent)

describe('whose card the name of a post gets', () => {
  it('is that of the member the post gives, and not of whoever the team calls by the same name', () => {
    render(shown(itemOf([post('decided', { from: 'backend', by: 'bob' }), post('written', { from: 'backend' })])))
    const cards = within(list()).getAllByTestId('card')
    // The first post's, then theirs, the oldest first.
    expect(cards).toHaveLength(3)
    expect(cards[1]).toHaveAttribute('data-member', 'bob')
    expect(cards[1]).not.toHaveAttribute('data-participant')
    expect(cards[2]).toHaveAttribute('data-participant', 'backend')
    expect(cards[2]).not.toHaveAttribute('data-member')
  })
})

describe('the place a post is about', () => {
  const text = '[place #p-1: Old heading]\nLooks fine.'

  it('is the heading of the page as it is now, when the page still has the place', () => {
    render(shown(itemOf([post(text)]), { places: [{ id: 'p-0', heading: 'Other' }, { id: 'p-1', heading: 'New heading' }] }))
    expect(screen.getByText('“New heading”')).toBeInTheDocument()
    expect(screen.getByText('Looks fine.')).toBeInTheDocument()
  })

  it('is the heading the line names when the page no longer has the place, or the page is not known', () => {
    const view = render(shown(itemOf([post(text)]), { places: [{ id: 'p-0', heading: 'Other' }] }))
    expect(screen.getByText('“Old heading”')).toBeInTheDocument()
    view.rerender(shown(itemOf([post(text)])))
    expect(screen.getByText('“Old heading”')).toBeInTheDocument()
  })

  it('is not said of a post with no place line, and a place with no words says only the place', () => {
    const view = render(shown(itemOf([post('Plain words.')])))
    expect(list().querySelector('.inbox-post-place')).toBeNull()
    expect(screen.getByText('Plain words.')).toBeInTheDocument()
    view.rerender(shown(itemOf([post('[place #p-1: Old heading]\n')])))
    expect(screen.getByText('“Old heading”')).toBeInTheDocument()
    expect(list().querySelector('.message-text')).toBeNull()
  })
})

describe('the posts of a request', () => {
  it('are listed oldest first, under the first post, raised by the drafter or else by the one it is from', () => {
    const view = render(shown(itemOf(posts(3))))
    expect(postTexts()).toEqual(['post 1', 'post 2', 'post 3'])
    const first = list().querySelector('.is-first') as HTMLElement
    expect(list().firstElementChild).toBe(first)
    expect(first.id).toBe('first-post-acme:app:r-1')
    expect(within(first).getByTestId('first-body')).toHaveAttribute('data-author', proposal().from)
    view.rerender(shown(itemOf(posts(1), { drafter: { label: 'Dana' } as FeedItem['drafter'] })))
    expect(within(list().querySelector('.is-first') as HTMLElement).getByTestId('first-body')).toHaveAttribute('data-author', 'Dana')
  })

  it('tell the first post that the page is not apart unless it is said to be', () => {
    const view = render(shown(itemOf(posts(1))))
    expect(screen.getByTestId('first-body')).toHaveAttribute('data-apart', 'false')
    view.rerender(shown(itemOf(posts(1)), { isPageApart: true }))
    expect(screen.getByTestId('first-body')).toHaveAttribute('data-apart', 'true')
  })

  it('say who wrote each: the reader as You, a person of the team by their label, any other by the name as it is', () => {
    const item = itemOf([post('mine', { by: 'owner' }), post('his', { from: 'backend', by: 'someone' }), post('agent’s', { from: 'stranger' })])
    render(shown(item))
    const whoOf = (text: string): string => (screen.getByText(text).closest('li') as HTMLElement).querySelector('[data-slot="message-who"]')?.textContent ?? ''
    expect(whoOf('mine')).toBe('You')
    // Whose card it would be is known to the reader.
    expect(within(screen.getByText('mine').closest('li') as HTMLElement).queryByTestId('card')).toBeNull()
    expect(whoOf('his')).toBe('Backend')
    expect(whoOf('agent’s')).toBe('stranger')
  })

  it('say the name as it is when the team’s view was not read', () => {
    render(shown(itemOf([post('his', { from: 'backend', by: 'someone' })], { view: undefined })))
    expect((screen.getByText('his').closest('li') as HTMLElement).querySelector('[data-slot="message-who"]')).toHaveTextContent('backend')
  })

  it('stand at the side of whoever wrote them: the reader’s own at the right in a bubble with only the time over it, any other’s at the left with the name and the time', () => {
    render(shown(itemOf([post('mine', { by: 'owner' }), post('his', { from: 'backend', by: 'someone' }), post('from no account', { from: 'You' })])))
    const rowOf = (text: string) => screen.getByText(text).closest('li') as HTMLElement
    const sideOf = (text: string) => rowOf(text).querySelector('[data-slot="message"]')?.getAttribute('data-align')
    const whoOf = (text: string) => rowOf(text).querySelector('[data-slot="message-who"]') as HTMLElement
    expect(sideOf('mine')).toBe('end')
    expect(rowOf('mine')).toHaveClass('is-mine')
    expect(whoOf('mine')).toHaveClass('sr-only')
    expect(rowOf('mine').querySelector('[data-slot="own-words"]')).toHaveTextContent('mine')
    // One that no account is named for is another's, whatever name it has.
    for (const [text, name] of [['his', 'Backend'], ['from no account', 'You']] as const) {
      expect(sideOf(text)).toBe('start')
      expect(rowOf(text)).not.toHaveClass('is-mine')
      expect(whoOf(text).closest('.sr-only')).toBeNull()
      expect(whoOf(text)).toHaveTextContent(name)
      expect(rowOf(text).querySelector('[data-slot="own-words"]')).toBeNull()
    }
    for (const text of ['mine', 'his', 'from no account']) {
      const time = rowOf(text).querySelector('time') as HTMLElement
      expect(time).toHaveAttribute('datetime', '2026-11-24T10:00:00Z')
      expect(time.closest('.sr-only')).toBeNull()
    }
  })

  it('mark the posts of the owners, and only those', () => {
    render(shown(itemOf([post('from an owner', { by: 'someone' }), post('from an agent')])))
    expect((screen.getByText('from an owner').closest('li') as HTMLElement).className).toBe('inbox-post is-owner')
    expect((screen.getByText('from an agent').closest('li') as HTMLElement).className).toBe('inbox-post')
  })

  it('say the option a post chose by its words, by its key when the request has no such option, and nothing when it chose none', () => {
    const [approve] = proposal().options
    render(shown(itemOf([post('chose well', { choice: (approve as { key: string }).key }), post('chose oddly', { choice: 'zzz' }), post('chose nothing')])))
    const choiceOf = (text: string): string | null => (screen.getByText(text).closest('li') as HTMLElement).querySelector('[data-slot="message-who"] ~ span')?.textContent ?? null
    expect(choiceOf('chose well')).toBe(`chose “${(approve as { text: string }).text}”`)
    expect(choiceOf('chose oddly')).toBe('chose “zzz”')
    expect(choiceOf('chose nothing')).toBeNull()
  })

  it('are each a row with a key of its own', () => {
    const errors = vi.spyOn(console, 'error').mockImplementation(() => undefined)
    render(shown(itemOf(posts(3))))
    expect(errors).not.toHaveBeenCalled()
    errors.mockRestore()
  })

  it('have no list of posts to fold when there is no thread', () => {
    render(shown(itemOf(undefined)))
    expect(postTexts()).toEqual([])
    expect(screen.queryByRole('button')).toBeNull()
  })
})

describe('the posts about a place of the page', () => {
  const placed = (index: number, number: number) => ({ key: `k-${index}`, index, number, place: { id: 'p-1', heading: 'Cost' }, isMine: false })
  const about = (text: string, at: string) => post(`[place #p-1: Cost]\n${text}`, { at })

  it('lead to the place by their quoted words, where the page can be asked to show it, and only while it has the place', async () => {
    const user = userEvent.setup()
    const onShow = vi.fn()
    const item = itemOf([about('too high', '2026-11-24T10:00:00Z')])
    const view = render(shown(item, { places: [{ id: 'p-1', heading: 'Cost' }], onShow }))
    await user.click(screen.getByRole('button', { name: '“Cost”' }))
    expect(onShow).toHaveBeenCalledWith('p-1')
    view.rerender(shown(item, { places: [], onShow }))
    expect(screen.queryByRole('button', { name: '“Cost”' })).toBeNull()
    expect(screen.getByText('Not a place of the page as it is now')).toBeInTheDocument()
  })

  it('have the place on the line of the name and the time, over their words, and as text where nothing can show it', () => {
    const item = itemOf([about('too high', '2026-11-24T10:00:00Z')])
    const view = render(shown(item, { hasFirst: false, places: [{ id: 'p-1', heading: 'Cost' }], onShow: vi.fn() }))
    const place = screen.getByRole('button', { name: '“Cost”' })
    expect(place).toHaveAttribute('title', 'Show it in the page')
    expect(place.closest('[data-slot="message-head"]')?.querySelector('time')).not.toBeNull()
    expect(screen.getByText('too high').closest('[data-slot="bubble"]')).not.toContainElement(place)
    view.rerender(shown(item, { hasFirst: false, places: [{ id: 'p-1', heading: 'Cost' }] }))
    expect(screen.queryByRole('button', { name: '“Cost”' })).toBeNull()
    expect(screen.getByText('“Cost”').closest('[title]')).toBeNull()
  })

  it('show characters that hide or turn text as marks, in the place as in the page’s own heading', () => {
    render(shown(itemOf([post('[place #p-9: Co\u202est]\nwhy')]), { hasFirst: false, places: [] }))
    expect(document.querySelector('.inbox-post-place')?.textContent).not.toContain('\u202e')
  })

  it('have the id of their pin, are marked with it, and unfold the older ones when theirs is among them', () => {
    const thread = [about('the oldest', '2026-11-24T09:00:00Z'), ...posts(7)]
    const view = render(shown(itemOf(thread), { hasFirst: false, placed: [placed(0, 1)] }))
    expect(screen.queryByText('the oldest')).toBeNull()
    view.rerender(shown(itemOf(thread), { hasFirst: false, placed: [placed(0, 1)], marked: 'k-0' }))
    const row = screen.getByText('the oldest').closest('li') as HTMLElement
    expect(row.id).toBe('page-comment-1')
    expect(row).toHaveClass('is-marked')
    expect(document.querySelectorAll('.is-marked')).toHaveLength(1)
  })

  it('stand without the explanation where it is read beside them, in the same order', () => {
    render(shown(itemOf(posts(8)), { hasFirst: false }))
    const comments = screen.getByRole('list', { name: 'Comments, oldest first' })
    expect(comments.querySelector('.is-first')).toBeNull()
    expect(screen.queryByTestId('first-body')).toBeNull()
    expect(comments.lastElementChild).toHaveTextContent(/post 8$/)
  })
})

describe('the older posts', () => {
  it('are behind a button over the newest six, and can be folded again', async () => {
    const user = userEvent.setup()
    render(shown(itemOf(posts(8))))
    expect(postTexts()).toEqual(['post 3', 'post 4', 'post 5', 'post 6', 'post 7', 'post 8'])
    expect(screen.getByRole('button', { name: 'Show 2 older' }).closest('li')?.nextElementSibling).toHaveTextContent(/post 3$/)
    await user.click(screen.getByRole('button', { name: 'Show 2 older' }))
    expect(postTexts()).toHaveLength(8)
    expect(screen.queryByRole('button', { name: /^Show/ })).toBeNull()
    await user.click(screen.getByRole('button', { name: 'Fold the older posts' }))
    expect(postTexts()).toHaveLength(6)
    expect(screen.getByRole('button', { name: 'Show 2 older' })).toBeInTheDocument()
  })

  it('have no button to fold them when six or fewer are left after they were opened', async () => {
    const user = userEvent.setup()
    const view = render(shown(itemOf(posts(8))))
    await user.click(screen.getByRole('button', { name: 'Show 2 older' }))
    view.rerender(shown(itemOf(posts(6))))
    expect(postTexts()).toHaveLength(6)
    expect(screen.queryByRole('button', { name: 'Fold the older posts' })).toBeNull()
    expect(screen.queryByRole('button', { name: /^Show/ })).toBeNull()
  })

  it('have no button at all with six posts', () => {
    render(shown(itemOf(posts(6))))
    expect(screen.queryByRole('button')).toBeNull()
  })
})

describe('the document of a request', () => {
  it('is offered with its length, and read in place once it is opened', async () => {
    const user = userEvent.setup()
    const request = { ...itemOf(posts(1)).request, document: '# The plan\n\nShip it.' }
    render(shown({ ...itemOf(posts(1)), request }))
    const details = list().querySelector('details.doc-body') as HTMLElement
    expect(within(details).getByText('Read the document (about 20 characters)')).toBeInTheDocument()
    await user.click(within(details).getByText(/^Read the document/))
    expect(await within(details).findByRole('heading', { name: 'The plan' })).toBeInTheDocument()
    expect(within(details).getByText('Ship it.')).toBeInTheDocument()
  })

  it('is not offered when the request has none', () => {
    render(shown(itemOf(posts(1))))
    expect(list().querySelector('details')).toBeNull()
  })
})
