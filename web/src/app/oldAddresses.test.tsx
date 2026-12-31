import { screen, waitFor } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { renderApp } from '../test/render'
import { createTestNode } from '../test/testDevice'
import { warmInbox } from '../test/warmPages'

beforeAll(() => Promise.all([warmInbox(), import('./UnknownAddress')]))

const node = () => createTestNode({ chart: 'sample', tickets: true, outcomes: true, members: true, history: 3, moreOrgs: true })

describe('an address that names no screen', () => {
  it.each(['/units/dev', '/overview', '/people', '/live', '/tickets', '/outcomes', '/costs', '/evaluation', '/members', '/history'])('%s opens none, and leads to none', async (path) => {
    const { history } = renderApp({ path, node: node(), enrolled: true })
    expect(await screen.findByText('This page was not found')).toBeInTheDocument()
    expect(history.location.pathname).toBe(path)
    expect(screen.getByRole('navigation', { name: 'Main menu' })).toBeInTheDocument()
  })
})

describe('an address that no page answers', () => {
  it.each([
    ['en', 'This page was not found', 'To the inbox', 'Inbox'],
    ['ja', 'このページは見つかりません', 'インボックスへ', 'インボックス'],
  ] as const)('is said in the language of the reader, with the way to the inbox (%s)', async (locale, line, way, inbox) => {
    const { history } = renderApp({ path: '/no/such/page', node: node(), enrolled: true, locale })
    expect(await screen.findByRole('alert')).toHaveTextContent(`${line}${way}`)
    expect(screen.queryByText('Not Found')).toBeNull()
    await userEvent.click(screen.getByRole('link', { name: way }))
    expect(await screen.findByRole('heading', { level: 1, name: inbox })).toBeInTheDocument()
    expect(history.location.pathname).toBe('/desk')
  })
})

it('leads the row the node’s speeds had in the settings to their page', async () => {
  const { history } = renderApp({ path: '/settings?item=speed', node: createTestNode({ metrics: 'usual' }), enrolled: true })
  expect(await screen.findByRole('heading', { level: 1, name: 'Latency' })).toBeInTheDocument()
  expect(history.location.pathname).toBe('/latency')
})

describe('a page of the organization that was a row of the settings', () => {
  it.each([
    ['members', 'Members'],
    ['history', 'History'],
    ['plugins', 'Plugins'],
    ['recoveryKey', 'Recovery key'],
  ])('is led from its old address, %s, to its page, in place and with the org it named', async (item, name) => {
    const all = createTestNode({ members: true, history: 3, plugins: 'sample', recoveryKeys: { acme: { isSet: true } } })
    const { history } = renderApp({ path: `/settings?item=${item}&org=acme`, node: all, enrolled: true })
    expect(await screen.findByRole('heading', { level: 2, name })).toBeInTheDocument()
    expect(history.location.pathname).toBe('/org')
    expect(Object.fromEntries(new URLSearchParams(history.location.search))).toEqual({ page: item, org: 'acme' })
    expect(history.length).toBe(1)
  })
})

describe('a search parameter that a screen does not have', () => {
  it('opens no unit on the organization screen, which is read from the path alone', async () => {
    const { history } = renderApp({ path: '/org?org=acme&unit=dev&team=app', node: node(), enrolled: true })
    expect((await screen.findAllByRole('group', { name: 'Tree of units' })).length).toBeGreaterThan(0)
    expect(history.location.pathname).toBe('/org')
    expect(screen.queryByRole('heading', { level: 2, name: 'Development' })).not.toBeInTheDocument()
  })

  it('narrows nothing in the inbox', async () => {
    renderApp({ path: '/desk?team=lab%2Fnotebook', moreOrgs: true })
    await waitFor(() => expect(screen.getByRole('button', { name: 'Filter' })).toBeEnabled())
    expect(screen.queryByRole('group', { name: 'Conditions applied' })).not.toBeInTheDocument()
  })
})
