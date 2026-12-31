import { fireEvent, render, screen, within } from '@testing-library/react'
import type { Me } from '@/api/clientApi'
import { I18nProvider } from '@/i18n'
import { NO_CONDITIONS, type Conditions } from '../../model/conditions'
import { SearchAndKinds } from './controls/SearchAndKinds'
import { InboxTop } from './InboxTop'
import type { Raiser } from './narrow/people'

const orgOf = (id: string, team: string) => ({ id, label: id.toUpperCase(), teams: [{ id: team, label: `Team ${team}` }] })
const meOf = (...orgs: ReturnType<typeof orgOf>[]) => ({ account: { id: 'alice' }, orgs, funding: [] }) as unknown as Me
const raisers: readonly Raiser[] = [{ org: 'acme', team: 'app', name: 'Bob', kind: 'human' }]

const BOB = { org: 'acme', team: 'app', name: 'Bob' }
const CAROL = { org: 'acme', team: 'app', name: 'Carol' }

function draw(conditions: Partial<Conditions> = {}, me: Me = meOf(orgOf('acme', 'app'))) {
  const changed: Conditions[] = []
  render(
    <I18nProvider initial="en">
      <InboxTop SearchAndKinds={SearchAndKinds} failures={0} onTryAgain={() => undefined} onStart={undefined} me={me} raisers={raisers} conditions={{ ...NO_CONDITIONS, ...conditions }} onChange={(next) => void changed.push(next)} shownCount={1} allCount={3} />
    </I18nProvider>,
  )
  return changed
}

describe('the kinds above the list', () => {
  it('have an icon each but the one for all, mark the kind that is on, and ask for the one pressed', () => {
    const changed = draw({ kind: 'request' })
    const kinds = within(screen.getByRole('group', { name: 'Kind' })).getAllByRole('button')
    // Each shows its kind in a word and is named by the whole kind, apart from the button that replies.
    expect(kinds.map((kind) => [kind.textContent, kind.getAttribute('aria-label'), kind.querySelector('svg') !== null, kind.getAttribute('aria-pressed')])).toEqual([
      ['All', null, false, 'false'],
      ['Reply', 'Needs a reply', true, 'true'],
      ['Sign', 'Needs a signature', true, 'false'],
    ])
    fireEvent.click(kinds[2] as HTMLElement)
    expect(changed).toEqual([{ ...NO_CONDITIONS, kind: 'sign' }])
  })

  it('stay as they are when the kind that is on is pressed: one of them always holds', () => {
    const changed = draw({ kind: 'request' })
    fireEvent.click(screen.getByRole('button', { name: 'Needs a reply' }))
    expect(changed).toEqual([])
  })
})

describe('the chips of what is in force', () => {
  it('are none for the kind, which its own button shows, but how many requests match is said', () => {
    draw({ kind: 'request' })
    const applied = within(screen.getByRole('group', { name: 'Conditions applied' }))
    expect(applied.queryAllByRole('button')).toEqual([])
    expect(applied.getByRole('status')).toHaveTextContent('1 of 3 requests match.')
  })

  it('are none for the order alone, and nothing is said to match, as it takes nothing out of the list', () => {
    draw({ sort: 'waiting' })
    expect(screen.queryByRole('group', { name: 'Conditions applied' })).toBeNull()
    expect(screen.queryByRole('status')).toBeNull()
  })

  it.each([
    ['two chips', { query: 'menu', froms: [BOB] }],
    ['a chip and the kind', { query: 'menu', kind: 'sign' }],
    ['a chip and the order', { query: 'menu', sort: 'waiting' }],
    ['the kind and the order', { kind: 'sign', sort: 'waiting' }],
  ] as const)('have one button that takes all of it off beside %s', (_what, held) => {
    const changed = draw(held as Partial<Conditions>)
    fireEvent.click(screen.getByRole('button', { name: 'Remove all' }))
    expect(changed).toEqual([NO_CONDITIONS])
  })

  it('have no such button beside one alone', () => {
    draw({ query: 'menu' })
    expect(screen.queryByRole('button', { name: 'Remove all' })).toBeNull()
  })

  it('take off the words, a place or a person, each its own alone', () => {
    const held = { query: 'menu', places: ['acme', 'acme/app'], froms: [BOB, CAROL] }
    const changed = draw(held)
    for (const name of ['“menu”', 'ACME', 'Team app', 'Team app / Bob']) fireEvent.click(screen.getByRole('button', { name: `Remove ${name}` }))
    const given = { ...NO_CONDITIONS, ...held }
    expect(changed).toEqual([{ ...given, query: '' }, { ...given, places: ['acme/app'] }, { ...given, places: ['acme'] }, { ...given, froms: [CAROL] }])
  })

  it('say the team of a person, and take off the one of that team alone where two teams have the name', () => {
    const elsewhere = { org: 'lab', team: 'web', name: 'Bob' }
    const changed = draw({ froms: [BOB, elsewhere] }, meOf(orgOf('acme', 'app'), orgOf('lab', 'web')))
    expect(screen.getByRole('button', { name: 'Remove ACME / Team app / Bob' })).toBeInTheDocument()
    fireEvent.click(screen.getByRole('button', { name: 'Remove LAB / Team web / Bob' }))
    expect(changed).toEqual([{ ...NO_CONDITIONS, froms: [BOB] }])
  })

  it('show the face of a person who raised a request of the list, and one that says no kind for a name that is not in it', () => {
    draw({ froms: [BOB, CAROL] })
    expect(screen.getByRole('button', { name: 'Remove Team app / Bob' }).querySelector('.participant-face')).toBeNull()
    expect(screen.getByRole('button', { name: 'Remove Team app / Carol' }).querySelector('.participant-face')).not.toBeNull()
  })

  it('name the org of a team only for someone who belongs to more than one', () => {
    draw({ places: ['acme/app'] }, meOf(orgOf('acme', 'app'), orgOf('lab', 'notebook')))
    expect(screen.getByRole('button', { name: 'Remove ACME / Team app' })).toBeInTheDocument()
  })
})
