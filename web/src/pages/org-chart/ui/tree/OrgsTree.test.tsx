import { act, screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { showSeveral } from '@/test/severalOrgs'

const partOf = (org: string): HTMLElement => screen.getByRole('region', { name: org })
const inOrg = async (org: string) => within(await screen.findByRole('region', { name: org }))
const read = async (): Promise<void> => {
  await (await inOrg('Acme')).findByRole('button', { name: 'Development' })
  await (await inOrg('Lab')).findByRole('button', { name: /^Research|^Development$/ })
  await (await inOrg('Club')).findByRole('button', { name: /^Garden/ })
}
/** The organizations in sight, from the top. */
const shown = (): string[] => screen.getAllByRole('region').map((one) => one.getAttribute('aria-label')).filter((name): name is string => ['Acme', 'Lab', 'Club'].includes(name ?? ''))

beforeEach(() => window.localStorage.clear())

describe('several organizations in one tree', () => {
  it('has each as a row at the top with its teams and members under it, one search, one edit button and no chips', async () => {
    showSeveral()
    await read()
    expect(shown()).toEqual(['Acme', 'Lab', 'Club'])
    for (const org of shown()) expect(partOf(org).querySelector('.unit-node')).toHaveTextContent(org)
    expect(screen.getAllByRole('searchbox')).toHaveLength(1)
    expect(screen.getAllByRole('button', { name: 'Change the organization' })).toHaveLength(1)
    expect(document.querySelectorAll('.unit-tree')).toHaveLength(1)
    expect(screen.queryByRole('group', { name: 'Org' })).toBeNull()
    expect(screen.queryByRole('region', { name: /version|definition/i })).toBeNull()
  })

  it('draws them all, whatever the browser kept of the chips that chose among them', async () => {
    window.localStorage.setItem('agency.orgs.chosen.alice.org', '["club"]')
    showSeveral()
    await read()
    expect(shown()).toEqual(['Acme', 'Lab', 'Club'])
  })

  it('folds one organization and leaves the others open', async () => {
    const user = userEvent.setup()
    showSeveral()
    await read()
    await user.click((await inOrg('Lab')).getByRole('button', { name: 'Fold Lab' }))
    expect(partOf('Lab').querySelector('.org-branch')).toHaveAttribute('aria-hidden', 'true')
    expect(partOf('Acme').querySelector('.org-branch')).toHaveAttribute('aria-hidden', 'false')
  })

  it('remembers a folded team for its own organization, though another has a team of the same id', async () => {
    const user = userEvent.setup()
    const first = showSeveral({ hasSameIds: true })
    await read()
    await user.click((await inOrg('Lab')).getByRole('button', { name: 'Fold Development' }))
    expect(within(partOf('Acme')).getByRole('button', { name: 'Fold Development' })).toBeInTheDocument()
    expect(window.localStorage.getItem('agency.orgchart.folded.lab')).toBe('["dev"]')
    expect(window.localStorage.getItem('agency.orgchart.folded.acme')).toBeNull()
    first.unmount()
    showSeveral({ hasSameIds: true })
    expect(await (await inOrg('Lab')).findByRole('button', { name: 'Open Development' })).toBeInTheDocument()
    expect(await (await inOrg('Acme')).findByRole('button', { name: 'Fold Development' })).toBeInTheDocument()
  })
})

describe('the one search over several organizations', () => {
  it('leaves only the organization that has a match, and brings the others back', async () => {
    const user = userEvent.setup()
    showSeveral()
    await read()
    await user.type(screen.getByRole('searchbox'), 'garden')
    expect(shown()).toEqual(['Club'])
    expect(screen.queryByText('Nothing found')).toBeNull()
    await user.clear(screen.getByRole('searchbox'))
    expect(shown()).toEqual(['Acme', 'Lab', 'Club'])
  })

  it('finds an organization by its own name, with all that is in it', async () => {
    const user = userEvent.setup()
    showSeveral()
    await read()
    await user.type(screen.getByRole('searchbox'), 'lab')
    expect(within(partOf('Lab')).getByRole('button', { name: /^Research/ })).toBeInTheDocument()
    expect(shown()).toContain('Lab')
    expect(shown()).not.toContain('Club')
  })

  it('finds an organization that has no team yet by its name, which says so under its row', async () => {
    const user = userEvent.setup()
    showSeveral({ empty: ['club'] })
    expect(await (await inOrg('Club')).findByText('Nothing yet')).toBeInTheDocument()
    await (await inOrg('Acme')).findByRole('button', { name: 'Development' })
    await (await inOrg('Lab')).findByRole('button', { name: /^Research/ })
    await user.type(screen.getByRole('searchbox'), 'club')
    expect(shown()).toEqual(['Club'])
    expect(within(partOf('Club')).getByRole('button', { name: 'Club' })).toBeInTheDocument()
  })

  it('says that nothing was found only once no organization has a match', async () => {
    const user = userEvent.setup()
    showSeveral()
    await read()
    await user.type(screen.getByRole('searchbox'), 'zzz')
    expect(screen.getByText('Nothing found')).toBeInTheDocument()
    expect(screen.queryAllByRole('region', { name: /Acme|Lab|Club/ })).toEqual([])
  })

  it('keeps an organization that was not read in sight and does not say that nothing was found', async () => {
    const user = userEvent.setup()
    showSeveral({ refused: ['/api/orgs/lab/chart'] })
    expect(await (await inOrg('Lab')).findByText(/^Could not load Lab/)).toBeInTheDocument()
    await (await inOrg('Club')).findByRole('button', { name: /^Garden/ })
    expect(await (await inOrg('Acme')).findByRole('button', { name: 'Development' })).toBeInTheDocument()
    await user.type(screen.getByRole('searchbox'), 'zzz')
    expect(shown()).toEqual(['Lab'])
    expect(screen.queryByText('Nothing found')).toBeNull()
  })
})

describe('one part shown alone among several organizations', () => {
  const way = () => within(screen.getByRole('navigation', { name: 'What is shown' }))

  it('is a team under its organization’s name, then the organization, and every one is back at the button', async () => {
    const user = userEvent.setup()
    showSeveral()
    await read()
    await user.click(within(partOf('Acme')).getByRole('button', { name: 'Show only Development' }))
    expect(shown()).toEqual(['Acme'])
    expect(way().getAllByRole('button').map((one) => one.textContent || one.getAttribute('aria-label'))).toEqual(['Acme', 'Product', 'Show every org'])
    await user.click(way().getByRole('button', { name: 'Acme' }))
    expect(shown()).toEqual(['Acme'])
    expect(within(partOf('Acme')).getByRole('button', { name: 'Product' })).toBeInTheDocument()
    expect(way().getByText('Acme')).toHaveAttribute('aria-current', 'true')
    await user.click(way().getByRole('button', { name: 'Show every org' }))
    expect(shown()).toEqual(['Acme', 'Lab', 'Club'])
  })

  it('is an organization at the button of its own row', async () => {
    const user = userEvent.setup()
    showSeveral()
    await read()
    await user.click(within(partOf('Lab')).getByRole('button', { name: 'Show only Lab' }))
    expect(shown()).toEqual(['Lab'])
    expect(within(partOf('Lab')).queryByRole('button', { name: 'Show only Lab' })).toBeNull()
  })

  it('brings every organization back when something is opened in another, though it has the same id', async () => {
    const user = userEvent.setup()
    const { history } = showSeveral({ hasSameIds: true })
    await read()
    await user.click(within(partOf('Acme')).getByRole('button', { name: 'Show only Development' }))
    act(() => history.push('/org/acme/dev'))
    await waitFor(() => expect(within(partOf('Acme')).getByRole('button', { name: 'Development', current: true })).toBeInTheDocument())
    expect(shown()).toEqual(['Acme'])
    act(() => history.push('/org/lab/dev'))
    await waitFor(() => expect(shown()).toEqual(['Acme', 'Lab', 'Club']))
  })
})
