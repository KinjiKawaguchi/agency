import { act, fireEvent, screen, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { createApiClient } from '@/api/client'
import { renderApp } from '@/test/render'
import { createTestNode } from '@/test/testDevice'

const LINK = 'https://acme.example/claim#code=made-up-code'
const opener = () => screen.findByRole('button', { name: 'Invite Dan (finance)' })

/** The form of a seat, open. `make` answers the request for the link in the node's place. */
async function openForm(make?: () => Promise<Response>) {
  const node = createTestNode({ members: true, claims: 'none' })
  const sent: string[] = []
  const client = createApiClient((request) => {
    const path = new URL(request.url, 'http://mock.local').pathname
    if (!path.endsWith('/claim-link')) return node.handle(request)
    sent.push(path)
    return make === undefined ? node.handle(request) : make()
  })
  renderApp({ path: '/org?page=members', node, client, enrolled: true })
  await userEvent.click(await opener())
  const form = within(screen.getByText('Dan (finance)').closest('li') as HTMLElement)
  expect(await form.findByLabelText('Their email address')).toHaveFocus()
  return { form, sent }
}

describe('Escape in the form of a claim link', () => {
  const heard = vi.fn()
  beforeEach(() => document.addEventListener('keydown', heard))
  afterEach(() => {
    document.removeEventListener('keydown', heard)
    heard.mockClear()
  })
  const escapes = () => heard.mock.calls.filter(([event]) => (event as KeyboardEvent).key === 'Escape')

  it('closes it, gives the keyboard back to the button that opened it, and goes no further', async () => {
    const { form } = await openForm()
    await userEvent.type(form.getByLabelText('Their email address'), 'dan@example.com{Escape}')
    expect(form.queryByLabelText('Their email address')).not.toBeInTheDocument()
    expect(await opener()).toHaveFocus()
    expect(escapes()).toHaveLength(0)
  })

  it('closes it while the link is being made, and lets go of what the node answers', async () => {
    let answer: (response: Response) => void = () => undefined
    const { form, sent } = await openForm(
      () =>
        new Promise((resolve) => {
          answer = resolve
        }),
    )
    await userEvent.type(form.getByLabelText('Their email address'), 'dan@example.com')
    await userEvent.click(form.getByRole('button', { name: 'Invite' }))
    expect(form.getByLabelText('Their email address')).toBeDisabled()
    await userEvent.keyboard('{Escape}')
    expect(form.queryByLabelText('Their email address')).not.toBeInTheDocument()
    expect(await opener()).toHaveFocus()
    await act(async () => answer(Response.json({ link: LINK, email: 'dan@example.com', localOnly: false })))
    expect(sent).toHaveLength(1)
    await userEvent.click(await opener())
    expect(form.getByLabelText('Their email address')).toHaveValue('')
    expect(screen.queryByText(LINK)).not.toBeInTheDocument()
  })

  it('closes first an explanation that is open in the row, and then the form', async () => {
    const { form } = await openForm()
    await userEvent.type(form.getByLabelText('Their email address'), 'dan@example.com{Enter}')
    const link = await form.findByText(LINK)
    const mark = form.getByRole('button', { name: 'About Dan (finance)' })
    const box = document.getElementById(mark.getAttribute('aria-controls') ?? '') as HTMLElement
    fireEvent(box, Object.assign(new Event('toggle'), { newState: 'open' }))
    await userEvent.keyboard('{Escape}')
    expect(link).toBeInTheDocument()
    fireEvent(box, Object.assign(new Event('toggle'), { newState: 'closed' }))
    await userEvent.keyboard('{Escape}')
    expect(link).not.toBeInTheDocument()
  })

  it('does nothing pressed elsewhere on the page, and neither does a press outside', async () => {
    const { form } = await openForm()
    screen.getByRole('searchbox').focus()
    await userEvent.keyboard('{Escape}')
    expect(escapes()).toHaveLength(1)
    await userEvent.click(screen.getByRole('heading', { level: 2, name: 'Members' }))
    expect(form.getByLabelText('Their email address')).toBeInTheDocument()
  })
})
