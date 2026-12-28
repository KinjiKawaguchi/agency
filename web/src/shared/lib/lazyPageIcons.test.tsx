import { render, screen } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { I18nProvider } from '@/i18n'
import { fetchPageIcons } from '@/icons/pageIcons'
import { lazyPage } from './lazyPage'
import { servedBuild } from './loading/servedBuild'

vi.mock('@/icons/pageIcons', () => ({ fetchPageIcons: vi.fn() }))
vi.mock('./loading/servedBuild', () => ({ servedBuild: vi.fn() }))

const Greeting = () => <p>Hello</p>
const draw = () => {
  const Page = lazyPage(() => Promise.resolve({ default: Greeting }))
  render(
    <I18nProvider initial="en">
      <Page />
    </I18nProvider>,
  )
}

describe('a page and the drawings of its icons', () => {
  beforeEach(() => {
    vi.spyOn(console, 'error').mockImplementation(() => undefined)
    vi.mocked(fetchPageIcons).mockReset()
    vi.mocked(servedBuild).mockResolvedValue('same')
  })
  afterEach(() => vi.restoreAllMocks())

  it('is a skeleton until both are here', async () => {
    let arrive: () => void = () => undefined
    vi.mocked(fetchPageIcons).mockReturnValue(new Promise((resolve) => (arrive = resolve)))
    draw()
    await new Promise((resolve) => setTimeout(resolve, 20))
    expect(screen.getByText('Loading…')).toBeInTheDocument()
    expect(screen.queryByText('Hello')).not.toBeInTheDocument()
    arrive()
    expect(await screen.findByText('Hello')).toBeInTheDocument()
  })

  it('says that it could not be loaded where the drawings did not come, and asks for them again', async () => {
    vi.mocked(fetchPageIcons).mockRejectedValueOnce(new Error('gone')).mockResolvedValue(undefined)
    draw()
    await userEvent.click(await screen.findByRole('button', { name: 'Load again' }))
    expect(await screen.findByText('Hello')).toBeInTheDocument()
    expect(fetchPageIcons).toHaveBeenCalledTimes(2)
  })
})
