import { act, createEvent, fireEvent, renderHook, screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { playPopovers } from '@/test/popovers'
import { refreshQueries } from '@/test/render'
import { showSeveral } from '@/test/severalOrgs'
import { useEditing } from '../tree/Editable'

const partOf = (org: string) => within(screen.getByRole('region', { name: org }))
const button = (name: string) => screen.findByRole('button', { name })
const adds = (org: string) => partOf(org).queryAllByRole('button', { name: /^Add to / })
const LATER = 'The changes of Acme come first'

/** Turns the editing on, once every tree is there and `orgs` have their controls. */
async function begin(options: Parameters<typeof showSeveral>[0] = {}, orgs: readonly string[] = ['Acme', 'Lab', 'Club']) {
  const user = userEvent.setup()
  const page = showSeveral(options)
  await waitFor(() => expect(screen.getAllByRole('group', { name: 'Tree of units' })).toHaveLength(3))
  await user.click(await button('Change the organization'))
  for (const org of orgs) await waitFor(() => expect(adds(org).length).toBeGreaterThan(1))
  return { ...page, user }
}

const change = async (user: ReturnType<typeof userEvent.setup>) => {
  await user.click(partOf('Acme').getByRole('button', { name: 'Take App lead out of the team' }))
  await screen.findByText('1 change')
}

beforeEach(() => window.localStorage.clear())

describe('the one edit button over several organizations', () => {
  it('gives controls to each that the viewer may change, and says of the other that it can’t be changed', async () => {
    const { drafts } = await begin({ notMine: ['club'] }, ['Acme', 'Lab'])
    expect(adds('Club')).toEqual([])
    expect(partOf('Club').queryAllByRole('button', { name: /^(Move|Take|Change) / })).toEqual([])
    expect(partOf('Club').getByRole('button', { name: /^Club/ })).toHaveAccessibleDescription('Can’t be changed')
    expect(partOf('Club').getByText('Can’t be changed')).toBeInTheDocument()
    expect(partOf('Lab').queryByText('Can’t be changed')).toBeNull()
    expect(drafts.toSorted()).toEqual(['GET /api/orgs/acme/draft', 'GET /api/orgs/lab/draft'])
    expect(screen.getAllByRole('button', { name: 'Finish editing' })).toHaveLength(1)
  })

  it('is not there where the viewer may change none, and reads no draft', async () => {
    const { drafts } = showSeveral({ notMine: ['acme', 'lab', 'club'] })
    await waitFor(() => expect(screen.getAllByRole('group', { name: 'Tree of units' })).toHaveLength(3))
    expect(screen.queryByRole('button', { name: 'Change the organization' })).toBeNull()
    expect(drafts).toEqual([])
  })

  it('ends the editing of all of them when nothing was changed', async () => {
    const { user } = await begin()
    await user.click(await button('Finish editing'))
    expect(await button('Change the organization')).toBeInTheDocument()
    for (const org of ['Acme', 'Lab', 'Club']) expect(adds(org)).toEqual([])
  })

  it('says in its own place why one of them gives no draft, and leaves the others to be changed', async () => {
    await begin({ refused: ['/api/orgs/lab/draft'] }, ['Acme', 'Club'])
    expect(await partOf('Lab').findByRole('alert')).toBeInTheDocument()
    expect(partOf('Lab').getByRole('button', { name: /^Research/ })).toBeInTheDocument()
    expect(adds('Lab')).toEqual([])
  })
})

describe('one draft at a time among several organizations', () => {
  it('takes the controls from the others at the first change, says whose changes come first, and gives them back once it is undone', async () => {
    const { user } = await begin()
    await change(user)
    expect(adds('Acme').length).toBeGreaterThan(1)
    for (const org of ['Lab', 'Club']) {
      expect(adds(org)).toEqual([])
      expect(partOf(org).getByText(LATER)).toBeInTheDocument()
    }
    expect(screen.getAllByRole('button', { name: 'Finish editing' })).toHaveLength(1)
    await user.click(partOf('Acme').getByRole('button', { name: 'Bring App lead back' }))
    await waitFor(() => expect(adds('Lab').length).toBeGreaterThan(1))
    expect(screen.queryByText(LATER)).toBeNull()
    expect(screen.queryByText('1 change')).toBeNull()
  })

  it('keeps the draft and its bar while a search hides its organization, another is shown alone, and the editing is ended', async () => {
    const { user, history } = await begin()
    await change(user)
    await user.type(screen.getByRole('searchbox'), 'garden')
    expect(screen.queryByRole('region', { name: 'Acme' })).toBeNull()
    expect(screen.getByText('1 change')).toBeVisible()
    await user.clear(screen.getByRole('searchbox'))
    await user.click(await button('Finish editing'))
    expect(screen.queryByText(LATER)).toBeNull()
    await user.click(partOf('Lab').getByRole('button', { name: 'Show only Lab' }))
    expect(screen.queryByRole('region', { name: 'Acme' })).toBeNull()
    expect(screen.getByText('1 change')).toBeVisible()
    await user.click(await button('Show every org'))
    act(() => history.push('/org/lab'))
    await waitFor(() => expect(history.location.pathname).toBe('/org/lab'))
    await user.click(await button('Change the organization'))
    expect(partOf('Acme').getByRole('button', { name: 'Bring App lead back' })).toBeInTheDocument()
    expect(adds('Lab')).toEqual([])
  })

  it('keeps the session with the first that took it, and gives it back for no other', () => {
    const { result } = renderHook(() => useEditing(false, ['acme', 'lab']))
    act(() => result.current.hold('acme'))
    act(() => result.current.hold('lab'))
    expect(result.current.org).toBe('acme')
    act(() => result.current.release('lab'))
    expect(result.current.org).toBe('acme')
  })

  it('sends the draft to its own organization and to no other', async () => {
    const { user, sent, drafts } = await begin({ hasSameIds: true })
    await change(user)
    await user.click(await button('Check'))
    await waitFor(() => expect(sent).toEqual([{ path: '/api/orgs/acme/draft', org: 'acme' }]))
    expect(drafts.filter((one) => one.startsWith('POST'))).toEqual(['POST /api/orgs/acme/draft'])
  })

  it('keeps the draft when the account leaves the other organizations, and when it joins one', async () => {
    let own: readonly string[] = ['acme', 'lab', 'club']
    const { user } = await begin({ only: () => own })
    await change(user)
    own = ['acme']
    await act(() => refreshQueries())
    await waitFor(() => expect(screen.queryByRole('region', { name: 'Lab' })).toBeNull())
    expect(screen.getByText('1 change')).toBeInTheDocument()
  })

  it('keeps the draft of the only organization when the account joins another', async () => {
    let own: readonly string[] = ['acme']
    const user = userEvent.setup()
    showSeveral({ only: () => own })
    await user.click(await button('Change the organization'))
    await user.click(await button('Take App lead out of the team'))
    own = ['acme', 'lab']
    await act(() => refreshQueries())
    expect(await screen.findByText('1 change')).toBeInTheDocument()
    expect(screen.queryByRole('region', { name: 'Lab' })).toBeNull()
    await user.click(await button('Bring App lead back'))
    await user.click(await button('Finish editing'))
    expect(await screen.findByRole('region', { name: 'Lab' })).toBeInTheDocument()
  })

  it('moves nothing from one organization to another, though both have a team of the same id', async () => {
    await begin({ hasSameIds: true })
    const held = { effectAllowed: '', dropEffect: '', setData: () => undefined }
    fireEvent.dragStart(partOf('Acme').getByRole('button', { name: 'Move App' }), { dataTransfer: held })
    const over = (org: string): boolean => {
      const row = partOf(org).getByRole('button', { name: 'Product' })
      const event = createEvent.dragOver(row, { dataTransfer: held })
      fireEvent(row, event)
      return event.defaultPrevented
    }
    expect(over('Lab')).toBe(false)
    expect(over('Acme')).toBe(true)
    fireEvent.drop(partOf('Lab').getByRole('button', { name: 'Product' }), { dataTransfer: held })
    expect(screen.queryByText('1 change')).toBeNull()
  })
})

describe('the settings of one organization among several', () => {
  it('hold the session while they are open, and give it back once they are closed with nothing changed', async () => {
    const { user } = await begin({ path: '/org/acme/app' })
    await user.click(await button('Settings of App'))
    expect(partOf('Lab').getByText(LATER)).toBeInTheDocument()
    await user.click(await button('Close settings'))
    await waitFor(() => expect(adds('Lab').length).toBeGreaterThan(1))
  })

  /** Adds a team at the top in the settings of Lab. */
  async function addNight() {
    const user = userEvent.setup()
    const page = showSeveral({ path: '/org/lab?settings=true' })
    playPopovers()
    const opener = await button('Add a team')
    await user.click(opener)
    // The tests' page does not open the popover that a button names.
    act(() => document.getElementById(opener.getAttribute('popovertarget') as string)?.showPopover())
    const add = within(await screen.findByRole('dialog', { name: 'Add a team' }))
    await user.type(add.getByRole('searchbox'), 'Night{Enter}')
    expect(await screen.findByText('1 change')).toBeInTheDocument()
    await user.click(await button('Change the organization'))
    return { ...page, user }
  }

  it('begin a draft from the teams at the top, which the others wait for', async () => {
    await addNight()
    expect(await partOf('Acme').findByText('The changes of Lab come first')).toBeInTheDocument()
    expect(adds('Acme')).toEqual([])
  })

  it('give the session back once the only team that was added is taken back, though they are still open', async () => {
    const { user } = await addNight()
    await partOf('Acme').findByText('The changes of Lab come first')
    // The row in the tree has the same button while the editing is on.
    await user.click(within(screen.getByRole('article', { name: 'Lab settings' })).getByRole('button', { name: 'Undo adding Night' }))
    await waitFor(() => expect(adds('Acme').length).toBeGreaterThan(1))
    expect(screen.queryByText('The changes of Lab come first')).toBeNull()
    expect(screen.getByRole('article', { name: 'Lab settings' })).toBeInTheDocument()
    expect(await button('Add a team')).toBeInTheDocument()
    expect(await button('Finish editing')).toBeInTheDocument()
  })
})
