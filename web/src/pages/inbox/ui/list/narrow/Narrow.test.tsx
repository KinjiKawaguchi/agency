import { fireEvent, render, screen } from '@testing-library/react'
import { QueryClient, QueryClientProvider } from '@tanstack/react-query'
import type { Me } from '@/api/clientApi'
import { I18nProvider } from '@/i18n'
import type { Locale } from '@/i18n/locale'
import { openMenu } from '@/test/inboxMenus'
import { NO_CONDITIONS, type Conditions } from '../../../model/conditions'
import type { RequestEntry } from '../../../model/entries'
import { Narrow } from './Narrow'
import { filterTree, sortChoice } from './menus'
import { placeUnder } from './NarrowMenu'
import { raisersOf, type Raiser } from './people'
import { branchesWith, type Branch } from '@/shared/ui/pick-tree'

beforeAll(() => Promise.all([filterTree.load(), sortChoice.load()]))

const acme = { id: 'acme', label: 'Acme', teams: [{ id: 'app', label: 'Kitchen' }, { id: 'site', label: 'Garden' }] }
const lab = { id: 'lab', label: 'Lab', teams: [{ id: 'app', label: 'Notebook' }] }
const meOf = (...orgs: unknown[]) => ({ account: { id: 'alice' }, orgs, funding: [] }) as unknown as Me
const RAISERS: readonly Raiser[] = [
  { org: 'acme', team: 'app', name: 'Bob', kind: 'human' },
  { org: 'acme', team: 'site', name: 'Lead', kind: 'agent' },
  { org: 'lab', team: 'app', name: 'Carol', kind: 'human' },
]

const BOB = { org: 'acme', team: 'app', name: 'Bob' }
const LEAD = { org: 'acme', team: 'site', name: 'Lead' }

function draw(conditions: Partial<Conditions> = {}, options: { me?: Me; locale?: Locale; raisers?: readonly Raiser[]; client?: QueryClient } = {}) {
  const changed: Conditions[] = []
  render(
    <I18nProvider initial={options.locale ?? 'en'}>
      <QueryClientProvider client={options.client ?? new QueryClient()}>
        <Narrow me={options.me ?? meOf(acme, lab)} raisers={options.raisers ?? RAISERS} conditions={{ ...NO_CONDITIONS, ...conditions }} onChange={(next) => void changed.push(next)} />
      </QueryClientProvider>
    </I18nProvider>,
  )
  return changed
}

/** The lines of the tree as they are drawn, each with how deep it is. */
const lines = (menu: ReturnType<typeof openMenu>): string[] =>
  menu.getAllByRole('checkbox').filter((box) => box.closest('ul') !== null).map((box) => {
    let depth = 0
    for (let list = box.closest('ul'); list !== null; list = list.parentElement?.closest('ul') ?? null) depth += 1
    return `${'-'.repeat(depth - 1)}${box.closest('label')?.querySelector('.pick-name')?.textContent}`
  })

describe('the button of the filter', () => {
  it('is named by its word alone and has no dot while no place and no person is chosen, whatever the words, the kind and the order', () => {
    draw({ query: 'menu', kind: 'request', sort: 'waiting' })
    const button = screen.getByRole('button', { name: 'Filter' })
    expect(button).not.toHaveClass('is-on')
    expect(button).toHaveAttribute('title', 'Filter')
  })

  it('says how many are chosen in its name and its title, and has a dot', () => {
    draw({ places: ['lab/app'], froms: [LEAD] })
    const button = screen.getByRole('button', { name: 'Filter (2)' })
    expect(button).toHaveClass('is-on')
    expect(button).toHaveAttribute('title', 'Filter (2)')
    expect(button).toHaveTextContent('')
  })

  it('says it in Japanese with the glossary word and full-width brackets', () => {
    draw({ froms: [LEAD, BOB] }, { locale: 'ja' })
    expect(screen.getByRole('button', { name: '絞り込み（2）' })).toHaveAttribute('title', '絞り込み（2）')
  })
})

describe('the line of what waits for another member', () => {
  it('stands over the tree, is off as given, and is put on and taken off by the same line', () => {
    const changed = draw()
    const menu = openMenu('Filter')
    const [first] = menu.getAllByRole('checkbox')
    expect(first).toBe(menu.getByRole('checkbox', { name: 'Also show what waits for another member' }))
    expect(first).not.toBeChecked()
    fireEvent.click(first as HTMLElement)
    expect(changed).toEqual([{ ...NO_CONDITIONS, hasOthers: true }])
  })

  it('counts as one choice of the filter while it is on', () => {
    const changed = draw({ hasOthers: true, froms: [LEAD] }, { locale: 'ja' })
    const box = openMenu('絞り込み（2）').getByRole('checkbox', { name: 'ほかのメンバーの返信待ちも表示' })
    expect(box).toBeChecked()
    fireEvent.click(box)
    expect(changed).toEqual([{ ...NO_CONDITIONS, froms: [LEAD] }])
  })
})

describe('the tree of the filter', () => {
  it('has the orgs, their teams, and in each team whoever raised a request there', () => {
    draw()
    expect(lines(openMenu('Filter'))).toEqual(['Acme', '-Kitchen', '--Bob', '-Garden', '--Lead', 'Lab', '-Notebook', '--Carol'])
  })

  it('has no line of an org for someone who belongs to one', () => {
    draw({}, { me: meOf(acme) })
    expect(lines(openMenu('Filter'))).toEqual(['Kitchen', '-Bob', 'Garden', '-Lead'])
  })

  it('includes nested teams from a chart already read, without fetching a chart for the filter', () => {
    const client = new QueryClient()
    client.setQueryData(['org-chart', 'acme'], { units: [{ id: 'app' }, { id: 'site', parent: 'app' }] })
    const changed = draw({}, { me: meOf(acme), client })
    const menu = openMenu('Filter')
    expect(lines(menu)).toEqual(['Kitchen', '-Bob', '-Garden', '--Lead'])
    fireEvent.click(menu.getByRole('checkbox', { name: 'Kitchen' }))
    expect(changed).toEqual([{ ...NO_CONDITIONS, places: ['acme/app', 'acme/site'] }])
    expect(client.isFetching()).toBe(0)
  })

  it('a chosen organization includes all its teams and people, and releasing one keeps its siblings', () => {
    const held = { places: ['acme'], froms: [LEAD] }
    const changed = draw(held)
    const menu = openMenu('Filter (2)')
    for (const name of ['Acme', 'Kitchen', 'Bob', 'Garden', 'Lead']) expect(menu.getByRole('checkbox', { name })).toBeChecked()
    expect(menu.getByRole('checkbox', { name: 'Notebook' })).not.toBeChecked()
    for (const name of ['Acme', 'Notebook', 'Lead', 'Bob']) fireEvent.click(menu.getByRole('checkbox', { name }))
    expect(changed).toEqual([
      NO_CONDITIONS, { ...NO_CONDITIONS, ...held, places: ['acme', 'lab/app'] },
      { ...NO_CONDITIONS, places: ['acme/app'] }, { ...NO_CONDITIONS, places: ['acme/site'] },
    ])
  })

  it('shows a partial team and replaces individual choices with the whole team on a click', () => {
    const changed = draw({ froms: [BOB] }, { raisers: [...RAISERS, { ...BOB, name: 'Another', kind: 'human' }] })
    const menu = openMenu('Filter (1)')
    const team = menu.getByRole('checkbox', { name: 'Kitchen' })
    expect(team).toBePartiallyChecked()
    expect(menu.getByRole('checkbox', { name: 'Acme' })).toBePartiallyChecked()
    fireEvent.click(team)
    expect(changed).toEqual([{ ...NO_CONDITIONS, places: ['acme/app'] }])
  })

  it('chooses a person in one team alone, where another team has the name too', () => {
    const changed = draw({ froms: [BOB] }, { raisers: [...RAISERS, { org: 'acme', team: 'site', name: 'Bob', kind: 'human' }] })
    const [here, there] = openMenu('Filter (1)').getAllByRole('checkbox', { name: 'Bob' }) as [HTMLElement, HTMLElement]
    expect(here).toBeChecked()
    expect(there).not.toBeChecked()
    fireEvent.click(there)
    fireEvent.click(here)
    expect(changed).toEqual([{ ...NO_CONDITIONS, froms: [BOB, { org: 'acme', team: 'site', name: 'Bob' }] }, { ...NO_CONDITIONS, froms: [] }])
  })

  it('is searched by a name, says when nothing is found, and starts anew the next time it is opened', () => {
    draw()
    const menu = openMenu('Filter')
    const type = (value: string) => fireEvent.change(menu.getByRole('searchbox', { name: 'Search by name or team' }), { target: { value } })
    type(' CAROL ')
    expect(lines(menu)).toEqual(['Lab', '-Notebook', '--Carol'])
    type('zzzz')
    expect(lines(menu)).toEqual([])
    expect(menu.getByRole('status')).toHaveTextContent('Nothing found')
    const popover = document.querySelector('.narrow-menu') as HTMLElement
    fireEvent(popover, Object.assign(new Event('toggle'), { oldState: 'open', newState: 'closed' }))
    expect(menu.getByRole('searchbox')).toHaveValue('')
    expect(lines(menu)).toHaveLength(8)
  })
})

describe('what the search of the tree leaves', () => {
  const branch = (name: string, under: Branch[] = []): Branch => ({ id: name, name, mark: null, isChosen: false, toggle: () => undefined, under })
  const named = (branches: readonly Branch[]): unknown[] => branches.map((one) => [one.name, named(one.under)])

  it('keeps all that a found line holds, and over a found line only the way to it', () => {
    const tree = [branch('Acme', [branch('Kitchen', [branch('Bob'), branch('Dan')]), branch('Garden', [branch('Bob')])])]
    expect(named(branchesWith(tree, 'kitchen'))).toEqual([['Acme', [['Kitchen', [['Bob', []], ['Dan', []]]]]]])
    expect(named(branchesWith(tree, 'dan'))).toEqual([['Acme', [['Kitchen', [['Dan', []]]]]]])
    expect(branchesWith(tree, 'x')).toEqual([])
  })
})

describe('whoever the filter offers', () => {
  it('is each one once for each team they raised a request in', () => {
    const entry = (org: string, team: string, raisedBy: string, kind?: 'human' | 'agent') => ({ org, team, raisedBy, item: { drafter: kind === undefined ? undefined : { kind } } }) as unknown as RequestEntry
    expect(raisersOf([entry('acme', 'app', 'Bob', 'human'), entry('acme', 'app', 'Bob', 'human'), entry('acme', 'site', 'Bob', 'human'), entry('acme', 'app', 'board')])).toEqual([
      { org: 'acme', team: 'app', name: 'Bob', kind: 'human' },
      { org: 'acme', team: 'site', name: 'Bob', kind: 'human' },
      { org: 'acme', team: 'app', name: 'board', kind: undefined },
    ])
  })
})

describe('the button of the order', () => {
  it('has three orders with an icon each, the one in force checked, and asks for the one pressed', () => {
    const changed = draw()
    const menu = openMenu('Sort')
    expect(menu.getAllByRole('radio').map((one) => [one.getAttribute('aria-checked'), one.closest('label')?.textContent, one.closest('label')?.querySelector('use')?.getAttribute('href')])).toEqual([
      ['true', 'Newest first', '#i-newest'],
      ['false', 'Oldest first', '#i-newest'],
      ['false', 'Most participants waiting first', '#i-people'],
    ])
    fireEvent.click(menu.getByRole('radio', { name: 'Most participants waiting first' }))
    expect(changed).toEqual([{ ...NO_CONDITIONS, sort: 'waiting' }])
  })

  it('names the oldest-first order on the sort button', () => {
    draw({ sort: 'oldest' }, { locale: 'ja' })
    expect(screen.getByRole('button', { name: '並べ替え：古い順' })).toHaveClass('is-on')
  })

  it('says the order in its name, and has a dot, once it is not the usual one', () => {
    draw({ sort: 'waiting' }, { locale: 'ja' })
    expect(screen.getByRole('button', { name: '並べ替え：待っている人が多い順' })).toHaveClass('is-on')
    expect(screen.getByRole('button', { name: '絞り込み' })).not.toHaveClass('is-on')
  })
})

describe('where a menu stands', () => {
  it('is under its button, their right edges in line, and never past an edge of the window', () => {
    expect(placeUnder({ right: 600, bottom: 40 }, 1280).inset).toBe('48px auto auto 280px')
    expect(placeUnder({ right: 200, bottom: 40 }, 1280).inset).toBe('48px auto auto 8px')
    expect(placeUnder({ right: 386, bottom: 40 }, 390).inset).toBe('48px auto auto 62px')
    expect(placeUnder({ right: 300, bottom: 40 }, 320).inset).toBe('48px auto auto 8px')
  })
})
