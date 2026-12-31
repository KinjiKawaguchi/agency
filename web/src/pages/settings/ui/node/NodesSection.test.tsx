import { screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { createApiClient } from '@/api/client'
import { renderApp } from '@/test/render'
import { createTestNode } from '@/test/testDevice'

const NATIVE = 'agencyNative'
const WORK = JSON.stringify({ others: [{ label: 'Work', origin: 'https://work.example.com' }] })
const kept = () => window.localStorage.getItem('agency.homeNodes')

async function open(options: Omit<Parameters<typeof renderApp>[0], 'path'> = {}, name = 'Home nodes') {
  renderApp({ path: '/settings?item=node', ...options })
  return within(await screen.findByRole('list', { name }))
}
const names = (list: Awaited<ReturnType<typeof open>>) => list.queryAllByRole('link').map((one) => one.textContent)

describe('the home nodes on their page of the settings', () => {
  afterEach(() => {
    Reflect.deleteProperty(window, NATIVE)
  })

  it('shows the one in use by its address, with the version it says it runs, and no name in the app bar', async () => {
    const list = await open()
    expect(list.getAllByRole('listitem')).toHaveLength(1)
    expect(list.getByText(window.location.host)).toBeInTheDocument()
    expect(list.getByText('In use')).toBeInTheDocument()
    expect(await list.findByText('v0.4.0')).toBeInTheDocument()
    expect(document.querySelector('.node-chip')).toBeNull()
  })

  it('says that the version could not be read, and nothing that stands for one', async () => {
    const node = createTestNode()
    const client = createApiClient((request) => (new URL(request.url, 'http://mock.local').pathname === '/api/about' ? Promise.resolve(new Response('{}', { status: 503 })) : node.handle(request)))
    const list = await open({ node, client })
    expect(await list.findByText('Its version could not be read', undefined, { timeout: 8000 })).toBeInTheDocument()
    expect(list.queryByText(/^v/)).not.toBeInTheDocument()
  }, 12_000)

  it('names the one in use once that is saved, and goes back to its address when the name is emptied', async () => {
    const user = userEvent.setup()
    window.localStorage.setItem('agency.homeNodes', WORK)
    const list = await open()
    expect(document.querySelector('.node-chip')).toHaveTextContent(window.location.host)
    const pencil = list.getByRole('button', { name: 'Rename this home node' })
    await user.click(pencil)
    expect(await list.findByLabelText('Name')).toHaveFocus()
    await user.type(list.getByLabelText('Name'), 'Personal')
    expect(document.querySelector('.node-chip'), 'nothing is named before it is saved').toHaveTextContent(window.location.host)
    await user.click(list.getByRole('button', { name: 'Save' }))
    expect(document.querySelector('.node-chip')).toHaveTextContent('Personal')
    expect(JSON.parse(kept() as string), 'kept where the name always was').toMatchObject({ self: 'Personal' })
    expect(list.getByText('Personal')).toBeInTheDocument()
    expect(list.getByText(window.location.host)).toBeInTheDocument()
    expect(list.queryByLabelText('Name')).not.toBeInTheDocument()
    expect(pencil).toHaveFocus()
    await user.click(pencil)
    expect(list.getByLabelText('Name')).toHaveValue('Personal')
    await user.clear(list.getByLabelText('Name'))
    await user.keyboard('{Enter}')
    expect(list.queryByText('Personal')).not.toBeInTheDocument()
    expect(document.querySelector('.node-chip')).toHaveTextContent(window.location.host)
  })

  it('keeps the name when the change of it is cancelled', async () => {
    const user = userEvent.setup()
    const before = JSON.stringify({ self: 'Personal', others: [] })
    window.localStorage.setItem('agency.homeNodes', before)
    const list = await open()
    await user.click(list.getByRole('button', { name: 'Rename this home node' }))
    await user.type(await list.findByLabelText('Name'), ' and more')
    await user.click(list.getByRole('button', { name: 'Cancel' }))
    expect(list.getByText('Personal')).toBeInTheDocument()
    expect(kept()).toBe(before)
  })

  it('adds a node as a link to its own origin, keeps it in this browser, and folds the form away', async () => {
    const user = userEvent.setup()
    const list = await open()
    await user.click(screen.getByRole('button', { name: 'Add a home node' }))
    const address = await screen.findByLabelText('Address')
    await waitFor(() => expect(address).toHaveFocus())
    await user.type(address, 'https://work.example.com/some/path')
    await user.type(screen.getByLabelText('Name (optional)'), 'Work')
    await user.click(screen.getByRole('button', { name: 'Add' }))
    const link = await list.findByRole('link', { name: 'Work' })
    expect(link).toHaveAttribute('href', 'https://work.example.com')
    expect(link).toHaveAttribute('rel', 'noopener noreferrer')
    expect(list.getByText('work.example.com')).toBeInTheDocument()
    expect(kept()).toContain('https://work.example.com')
    expect(screen.queryByLabelText('Address')).not.toBeInTheDocument()
    await waitFor(() => expect(screen.getByRole('button', { name: 'Add a home node' })).toHaveFocus())
  })

  it('calls a node without a name by its address, once', async () => {
    const user = userEvent.setup()
    const list = await open()
    await user.click(screen.getByRole('button', { name: 'Add a home node' }))
    await user.type(await screen.findByLabelText('Address'), 'lab.example.com{Enter}')
    expect(list.getAllByText('lab.example.com')).toHaveLength(1)
    expect(await list.findByRole('link', { name: 'lab.example.com' })).toHaveAttribute('href', 'https://lab.example.com')
  })

  it.each([
    ['', 'Enter the address of the home node.'],
    ['http://work.example.com', 'Enter an address that starts with https. Only a node on this machine may use http.'],
    ['https://bob:secret@work.example.com', 'Leave any name and password out of the address.'],
    ['ftp://work.example.com', 'This is not an address. Enter it as https://agency.example.com.'],
  ])('says what is wrong with the address "%s", and adds nothing', async (address, said) => {
    const user = userEvent.setup()
    const list = await open()
    await user.click(screen.getByRole('button', { name: 'Add a home node' }))
    const field = await screen.findByLabelText('Address')
    if (address !== '') await user.type(field, address)
    await user.click(screen.getByRole('button', { name: 'Add' }))
    expect(await screen.findByRole('alert')).toHaveTextContent(said)
    expect(field).toBeInvalid()
    expect(field).toHaveAccessibleDescription(said)
    expect(names(list)).toEqual([])
    expect(kept()).toBeNull()
    await user.type(field, '/')
    expect(screen.queryByRole('alert')).not.toBeInTheDocument()
    expect(field).toBeValid()
  })

  it('does not add the one that is open: the form stays and says so', async () => {
    const user = userEvent.setup()
    const list = await open()
    await user.click(screen.getByRole('button', { name: 'Add a home node' }))
    await user.type(await screen.findByLabelText('Address'), `${window.location.origin}{Enter}`)
    expect(await screen.findByRole('alert')).toHaveTextContent('This is the home node you have open.')
    expect(names(list)).toEqual([])
    expect(kept()).toBeNull()
  })

  it('takes a node off the list', async () => {
    window.localStorage.setItem('agency.homeNodes', WORK)
    const list = await open()
    await userEvent.setup().click(list.getByRole('button', { name: 'Take Work off the list' }))
    expect(names(list)).toEqual([])
    expect(kept()).not.toContain('work.example.com')
  })

  it('shows only the one in use in the iPhone app, whose own switcher owns the nodes, with nothing to change', async () => {
    Object.defineProperty(window, NATIVE, { value: { platform: 'ios', push: null }, configurable: true })
    window.localStorage.setItem('agency.homeNodes', WORK)
    const list = await open()
    expect(list.getAllByRole('listitem')).toHaveLength(1)
    expect(names(list)).toEqual([])
    expect(list.queryByRole('button')).not.toBeInTheDocument()
    expect(screen.queryByRole('button', { name: 'Add a home node' })).not.toBeInTheDocument()
    expect(document.querySelector('.node-chip')).toBeNull()
  })

  it('reads in Japanese', async () => {
    window.localStorage.setItem('agency.homeNodes', WORK)
    const list = await open({ locale: 'ja' }, 'ホームノード')
    expect(list.getByText('使用中')).toBeInTheDocument()
    expect(list.getByRole('button', { name: 'Workを一覧から外す' })).toHaveTextContent('一覧から外す')
    expect(screen.getByRole('button', { name: 'ホームノードを追加' })).toBeInTheDocument()
  })

  describe('the nodes the node’s configuration names', () => {
    const node = () => createTestNode({ homeNodes: [{ label: 'Work', url: 'https://work.example.com' }] })

    it('are links without a way to take them off, say why, and name this node in the app bar', async () => {
      const list = await open({ node: node() })
      expect(await list.findByRole('link', { name: 'Work' })).toHaveAttribute('href', 'https://work.example.com')
      expect(list.getByText('Node’s configuration')).toBeInTheDocument()
      expect(list.getByRole('button', { name: 'Why Work stays in the list' })).toBeInTheDocument()
      expect(list.queryByRole('button', { name: 'Take Work off the list' })).not.toBeInTheDocument()
      expect(document.querySelector('.node-chip')).not.toBeNull()
    })

    it('come before the ones the owner adds here, which can still be taken off', async () => {
      const user = userEvent.setup()
      const list = await open({ node: node() })
      await list.findByRole('link', { name: 'Work' })
      await user.click(screen.getByRole('button', { name: 'Add a home node' }))
      await user.type(await screen.findByLabelText('Address'), 'https://lab.example.com')
      await user.type(screen.getByLabelText('Name (optional)'), 'Lab{Enter}')
      await waitFor(() => expect(names(list)).toEqual(['Work', 'Lab']))
      await user.click(list.getByRole('button', { name: 'Take Lab off the list' }))
      expect(names(list)).toEqual(['Work'])
    })

    it('are not added a second time: the form stays and says that it is in the list', async () => {
      const user = userEvent.setup()
      const list = await open({ node: node() })
      await list.findByRole('link', { name: 'Work' })
      await user.click(screen.getByRole('button', { name: 'Add a home node' }))
      await user.type(await screen.findByLabelText('Address'), 'https://work.example.com/')
      await user.type(screen.getByLabelText('Name (optional)'), 'My work{Enter}')
      expect(await screen.findByRole('alert')).toHaveTextContent('This home node is in the list already.')
      expect(screen.getByLabelText('Address')).toBeInvalid()
      expect(names(list)).toEqual(['Work'])
      expect(kept()).toBeNull()
    })
  })
})
