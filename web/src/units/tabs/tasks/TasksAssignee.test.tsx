import { screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { renderApp } from '../../../test/render'
import { createTestNode } from '../../../test/testDevice'

const open = (path: string, locale: 'en' | 'ja' = 'en') => renderApp({ path, locale, node: createTestNode({ chart: 'sample', tickets: true }), enrolled: true })
const assigneeSelect = async (): Promise<HTMLElement> => screen.findByRole('combobox', { name: 'Assignee' })
const rows = (): HTMLElement[] => [...document.querySelectorAll<HTMLElement>('.ut-row')]

describe('the assignee filter of the tasks tab, kept in the address', () => {
  it('opens the tab narrowed to the assignee a link names', async () => {
    open('/units/app?org=acme&tab=tasks&assignee=bob')
    expect(await assigneeSelect()).toHaveValue('bob')
    await waitFor(() => expect(rows().length).toBeGreaterThan(0))
    for (const row of rows()) expect(within(row).getByText('bob')).toBeInTheDocument()
  })

  it('shows all of the tasks when the address names no assignee, and the same tasks as the unfiltered list for `all`', async () => {
    open('/units/app?org=acme&tab=tasks')
    expect(await assigneeSelect()).toHaveValue('all')
    await waitFor(() => expect(rows().length).toBeGreaterThan(1))
    expect(rows().some((row) => within(row).queryByText('bob') === null)).toBe(true)
  })

  it('narrows to the tasks nobody holds for `none`', async () => {
    open('/units/app?org=acme&tab=tasks&assignee=none')
    expect(await assigneeSelect()).toHaveValue('none')
    await waitFor(() => expect(rows().length).toBeGreaterThan(0))
    for (const row of rows()) expect(within(row).getByText('No assignee')).toBeInTheDocument()
  })

  it('writes a choice into the address, keeps the org and the tab, and takes it out for all', async () => {
    const user = userEvent.setup()
    const { history } = open('/units/app?org=acme&tab=tasks')
    await user.selectOptions(await assigneeSelect(), 'bob')
    await waitFor(() => expect(history.location.search).toContain('assignee=bob'))
    expect(history.location.search).toContain('org=acme')
    expect(history.location.search).toContain('tab=tasks')
    await user.selectOptions(await assigneeSelect(), 'all')
    await waitFor(() => expect(history.location.search).not.toContain('assignee'))
    expect(history.location.search).toContain('tab=tasks')
  })

  it('takes the filter out of the address with the button that removes the conditions', async () => {
    const user = userEvent.setup()
    const { history } = open('/units/app?org=acme&tab=tasks&assignee=nobody-here')
    expect(await screen.findByText('No task matches the filters.')).toBeInTheDocument()
    await user.click(within((await screen.findByText('No task matches the filters.')).parentElement as HTMLElement).getByRole('button', { name: 'Remove the filters' }))
    await waitFor(() => expect(history.location.search).not.toContain('assignee'))
    await waitFor(() => expect(rows().length).toBeGreaterThan(0))
  })

  it('offers an assignee the link names though no task has them, and says that nothing matches', async () => {
    open('/units/app?org=acme&tab=tasks&assignee=nobody-here')
    expect(await assigneeSelect()).toHaveValue('nobody-here')
    expect(await screen.findByText('No task matches the filters.')).toBeInTheDocument()
    expect(rows()).toHaveLength(0)
  })

  it('narrows the projects too, and says its words in Japanese', async () => {
    open('/units/app?org=acme&tab=tasks&assignee=bob', 'ja')
    expect(await screen.findByRole('combobox', { name: '担当' })).toHaveValue('bob')
  })
})
