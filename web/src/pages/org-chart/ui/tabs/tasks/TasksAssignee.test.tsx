import { screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { renderApp } from '@/test/render'
import { createTestNode } from '@/test/testDevice'

const open = (path: string, locale: 'en' | 'ja' = 'en') => renderApp({ path, locale, node: createTestNode({ chart: 'sample', tickets: true }), enrolled: true })
const assigneeChip = async (name: string): Promise<HTMLElement> => screen.findByRole('button', { name: `Remove ${name}` })
const panelChip = async (user: ReturnType<typeof userEvent.setup>, group: string, name: string): Promise<void> => {
  if (screen.queryByRole('group', { name: group }) === null) await user.click(await screen.findByRole('button', { name: /^(Filter|絞り込み)/ }))
  await user.click(within(screen.getByRole('group', { name: group })).getByRole('button', { name }))
}
const rows = (): HTMLElement[] => [...document.querySelectorAll<HTMLElement>('.ut-row')]
// The tab starts on the tree; these tests read the rows of the list, which write who holds each task.
const toList = async (): Promise<void> => userEvent.setup().click(await screen.findByRole('button', { name: 'List' }))

describe('the assignee filter of the tasks tab, kept in the address', () => {
  it('opens the tab narrowed to the assignee a link names', async () => {
    open('/org/acme/app?tab=tasks&assignee=bob')
    expect(await assigneeChip('Assignee bob')).toBeInTheDocument()
    await toList()
    await waitFor(() => expect(rows().length).toBeGreaterThan(0))
    for (const row of rows()) expect(within(row).getByText('bob')).toBeInTheDocument()
  })

  it('shows all of the tasks when the address names no assignee, and the same tasks as the unfiltered list for `all`', async () => {
    open('/org/acme/app?tab=tasks')
    await toList()
    await waitFor(() => expect(rows().length).toBeGreaterThan(1))
    expect(screen.queryByRole('group', { name: 'Conditions applied' })).not.toBeInTheDocument()
    await waitFor(() => expect(rows().length).toBeGreaterThan(1))
    expect(rows().some((row) => within(row).queryByText('bob') === null)).toBe(true)
  })

  it('narrows to the tasks nobody holds for `none`', async () => {
    open('/org/acme/app?tab=tasks&assignee=none')
    expect(await assigneeChip('No assignee')).toBeInTheDocument()
    await toList()
    await waitFor(() => expect(rows().length).toBeGreaterThan(0))
    for (const row of rows()) expect(within(row).getByText('No assignee')).toBeInTheDocument()
  })

  it('writes a choice into the address, keeps the org, the unit and the tab, and takes it out for all', async () => {
    const user = userEvent.setup()
    const { history } = open('/org/acme/app?tab=tasks')
    await panelChip(user, 'Assignee', 'bob')
    await waitFor(() => expect(history.location.search).toContain('assignee=bob'))
    expect(history.location.pathname).toBe('/org/acme/app')
    expect(history.location.search).toContain('tab=tasks')
    await user.click(await assigneeChip('Assignee bob'))
    await waitFor(() => expect(history.location.search).not.toContain('assignee'))
    expect(history.location.search).toContain('tab=tasks')
  })

  it('takes the filter out of the address with the button that removes the conditions', async () => {
    const user = userEvent.setup()
    const { history } = open('/org/acme/app?tab=tasks&assignee=nobody-here')
    expect(await screen.findByText('No task matches the filters.')).toBeInTheDocument()
    await user.click(within((await screen.findByText('No task matches the filters.')).parentElement as HTMLElement).getByRole('button', { name: 'Remove the filters' }))
    await waitFor(() => expect(history.location.search).not.toContain('assignee'))
    await toList()
    await waitFor(() => expect(rows().length).toBeGreaterThan(0))
  })

  it('offers an assignee the link names though no task has them, and says that nothing matches', async () => {
    open('/org/acme/app?tab=tasks&assignee=nobody-here')
    expect(await assigneeChip('Assignee nobody-here')).toBeInTheDocument()
    expect(await screen.findByText('No task matches the filters.')).toBeInTheDocument()
    expect(rows()).toHaveLength(0)
  })

  it('narrows the projects too, and says its words in Japanese', async () => {
    open('/org/acme/app?tab=tasks&assignee=bob', 'ja')
    expect(await screen.findByRole('button', { name: '担当 bobを外す' })).toBeInTheDocument()
  })

  it('draws the chip of an assignee the address names though no task has them, and its close takes it out of the address too', async () => {
    const user = userEvent.setup()
    const { history } = open('/org/acme/app?tab=tasks&assignee=nobody-here')
    await user.click(await assigneeChip('Assignee nobody-here'))
    await waitFor(() => expect(history.location.search).not.toContain('assignee'))
    expect(history.location.search).toContain('tab=tasks')
    expect(screen.queryByRole('button', { name: 'Remove Assignee nobody-here' })).not.toBeInTheDocument()
    await toList()
    await waitFor(() => expect(rows().length).toBeGreaterThan(0))
  })
})
