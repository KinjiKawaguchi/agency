import { screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { openDecide } from '@/test/inboxMenus'
import { renderApp } from '@/test/render'
import { createTestNode } from '@/test/testDevice'
import { PROPOSAL_OPEN } from '@/test/views'

const whole = (): string | undefined => document.documentElement.dataset.whole
const ENTER = 'Show this request in full screen'
const LEAVE = 'Leave full screen'

async function open() {
  const page = renderApp({ node: createTestNode(), path: PROPOSAL_OPEN, enrolled: true })
  await screen.findByRole('button', { name: ENTER })
  return page
}

describe('the open request over the whole window', () => {
  it('gives the window back at its button and at Escape', async () => {
    const user = userEvent.setup()
    await open()
    await user.click(screen.getByRole('button', { name: ENTER }))
    expect(whole()).toBe('page')
    await user.click(screen.getByRole('button', { name: LEAVE }))
    expect(whole()).toBeUndefined()
    await user.click(screen.getByRole('button', { name: ENTER }))
    await user.keyboard('{Escape}')
    expect(whole()).toBeUndefined()
  })

  it('keeps it as another request opens, and gives it back when the inbox is left', async () => {
    const user = userEvent.setup()
    const { unmount } = await open()
    const first = screen.getByRole('article').querySelector('h2')?.textContent
    await user.click(screen.getByRole('button', { name: ENTER }))
    await user.keyboard('j')
    await waitFor(() => expect(screen.getByRole('article').querySelector('h2')?.textContent).not.toBe(first))
    expect(whole()).toBe('page')
    expect(within(screen.getByRole('article')).getByRole('button', { name: LEAVE })).toBeInTheDocument()
    unmount()
    expect(whole()).toBeUndefined()
  })

  it('keeps it at an Escape that closes the menu to decide', async () => {
    const user = userEvent.setup()
    await open()
    await user.click(screen.getByRole('button', { name: ENTER }))
    await openDecide()
    await user.keyboard('{Escape}')
    await waitFor(() => expect(document.querySelector('.inbox-decide-menu')).toBeNull())
    expect(whole()).toBe('page')
    await user.keyboard('{Escape}')
    expect(whole()).toBeUndefined()
  })
})
