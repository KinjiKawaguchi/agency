import { fireEvent, screen, waitFor, within } from '@testing-library/react'
import { renderApp } from '../test/render'
import { createTestNode } from '../test/testDevice'

const fault = vi.hoisted(() => ({ page: false, shell: false }))
vi.mock('../pages/latency', () => ({
  LatencyPage: () => {
    if (fault.page) throw new Error('drawn badly')
    return <p>The page is here</p>
  },
}))
vi.mock('./ShellTop', () => ({
  ShellTop: () => {
    if (fault.shell) throw new Error('drawn badly')
    return null
  },
}))

const LINE = 'This page could not be loaded.'
const show = (locale: 'en' | 'ja' = 'en') => renderApp({ path: '/latency', node: createTestNode({ metrics: 'usual' }), enrolled: true, locale })
/** What the console was told, in one text: React hands it the error itself. */
const told = (said: { mock: { calls: unknown[][] } }): string => said.mock.calls.flat().map(String).join('\n')

describe('an error thrown while a page is drawn', () => {
  let consoleError: ReturnType<typeof vi.spyOn>
  const original = window.location

  beforeEach(() => {
    fault.page = false
    fault.shell = false
    consoleError = vi.spyOn(console, 'error').mockImplementation(() => undefined)
    vi.spyOn(console, 'warn').mockImplementation(() => undefined)
  })
  afterEach(() => {
    Object.defineProperty(window, 'location', { configurable: true, value: original })
    vi.restoreAllMocks()
  })

  it('draws the page where nothing is wrong', async () => {
    show()
    expect(await screen.findByText('The page is here')).toBeInTheDocument()
    expect(screen.queryByText(LINE)).not.toBeInTheDocument()
  })

  it('puts the notice in the place of the page, beside the menu, and leaves the error to the console', async () => {
    fault.page = true
    show()
    const notice = (await screen.findByText(LINE)).closest('[role="alert"]') as HTMLElement
    expect(screen.getByRole('main')).toContainElement(notice)
    expect(screen.getByRole('navigation', { name: 'Main menu' })).toBeInTheDocument()
    expect(screen.queryByText('Something went wrong!')).not.toBeInTheDocument()
    expect(screen.queryByText(/drawn badly/)).not.toBeInTheDocument()
    expect(told(consoleError)).toContain('drawn badly')
  })

  it('loads the whole app again when a person asks for it, and never by itself', async () => {
    fault.page = true
    show()
    const line = await screen.findByText(LINE)
    const reload = vi.fn()
    Object.defineProperty(window, 'location', { configurable: true, value: { ...original, reload } })
    expect(reload).not.toHaveBeenCalled()
    fireEvent.click(within(line.closest('[role="alert"]') as HTMLElement).getByRole('button', { name: 'Reload' }))
    expect(reload).toHaveBeenCalledOnce()
  })

  it('goes away as another page is opened from the menu', async () => {
    fault.page = true
    show()
    await screen.findByText(LINE)
    fireEvent.click(within(screen.getByRole('navigation', { name: 'Main menu' })).getByRole('link', { name: 'Settings' }))
    await waitFor(() => expect(screen.queryByText(LINE)).not.toBeInTheDocument())
    expect(screen.getByRole('navigation', { name: 'Main menu' })).toBeInTheDocument()
  })

  it('says so in Japanese too, and where what stands around the page is at fault', async () => {
    fault.shell = true
    show('ja')
    expect(await screen.findByText('このページを読み込めませんでした。')).toBeInTheDocument()
    expect(screen.getByRole('button', { name: '再読み込み' })).toBeInTheDocument()
    expect(screen.queryByText('Something went wrong!')).not.toBeInTheDocument()
  })
})
