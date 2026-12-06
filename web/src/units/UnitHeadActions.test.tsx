import { screen, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { createApiClient } from '../api/client'
import { renderApp } from '../test/render'
import { createTestNode } from '../test/testDevice'
import { warmUnitPages } from '../test/warmPages'

beforeAll(() => warmUnitPages())

const NEW_TASK = { name: 'New task' }
const groupOf = async (locale: 'en' | 'ja' = 'en') => within(await screen.findByRole('group', { name: locale === 'ja' ? /の操作$/ : /^Actions of / }, { timeout: 5000 }))

describe('the actions of a unit page’s head', () => {
  it.each(['state', 'tasks', 'budget'])('asks for a task from the head on the %s tab, and the sheet opens', async (tab) => {
    const user = userEvent.setup()
    renderApp({ path: `/org/acme/app?tab=${tab}`, node: createTestNode({ chart: 'sample', tickets: true, createTicket: true }), enrolled: true })
    await user.click(await (await groupOf()).findByRole('button', NEW_TASK, { timeout: 5000 }))
    expect(await screen.findByRole('dialog', NEW_TASK)).toBeInTheDocument()
  })

  it('has no word button for a new task inside the tasks tab: the head’s icon is the one way to it', async () => {
    renderApp({ path: '/org/acme/app?tab=tasks', node: createTestNode({ chart: 'sample', tickets: true, createTicket: true }), enrolled: true })
    await (await groupOf()).findByRole('button', NEW_TASK, { timeout: 5000 })
    await screen.findByRole('button', { name: /Fix the date on the invoice page/ }, { timeout: 5000 })
    const frame = document.querySelector<HTMLElement>('.unit-frame')
    expect(frame).not.toBeNull()
    expect(within(frame as HTMLElement).queryByRole('button', NEW_TASK)).not.toBeInTheDocument()
    expect(screen.getAllByRole('button', NEW_TASK)).toHaveLength(1)
  })

  it('draws the action as an icon with the word as its name and title, and no text', async () => {
    renderApp({ path: '/org/acme/app?tab=state', node: createTestNode({ chart: 'sample', tickets: true, createTicket: true }), enrolled: true })
    const button = await (await groupOf()).findByRole('button', NEW_TASK, { timeout: 5000 })
    expect(button).toHaveAttribute('title', 'New task')
    expect(button.textContent).toBe('')
    expect(button.querySelector('svg')).not.toBeNull()
  })

  it('does not draw it where the node does not list the capability to ask for a task', async () => {
    renderApp({ path: '/org/acme/app?tab=state', node: createTestNode({ chart: 'sample', tickets: true }), enrolled: true })
    await screen.findByRole('navigation', { name: /^Pages of / }, { timeout: 5000 })
    await new Promise((resolve) => setTimeout(resolve, 300))
    expect(screen.queryByRole('button', NEW_TASK)).not.toBeInTheDocument()
  })

  it('does not draw it, and does not read the tickets for it, for a viewer who does not have the tasks tab', async () => {
    const node = createTestNode({ chart: 'sample', createTicket: true })
    const reads: string[] = []
    const client = createApiClient(async (request) => {
      const { pathname } = new URL(request.url, 'http://mock.local')
      if (pathname.endsWith('/tickets')) reads.push(pathname)
      return node.handle(request)
    })
    renderApp({ path: '/org/acme/app?tab=state', node, client, enrolled: true })
    await screen.findByRole('navigation', { name: /^Pages of / }, { timeout: 5000 })
    await new Promise((resolve) => setTimeout(resolve, 300))
    expect(screen.queryByRole('link', { name: 'Tasks' })).not.toBeInTheDocument()
    expect(screen.queryByRole('button', NEW_TASK)).not.toBeInTheDocument()
    expect(reads).toEqual([])
  })

  it('says its words in Japanese', async () => {
    renderApp({ path: '/org/acme/app?tab=state', locale: 'ja', node: createTestNode({ chart: 'sample', tickets: true, createTicket: true }), enrolled: true })
    const button = await (await groupOf('ja')).findByRole('button', { name: '新しいタスク' }, { timeout: 5000 })
    expect(button).toHaveAttribute('title', '新しいタスク')
  })
})
