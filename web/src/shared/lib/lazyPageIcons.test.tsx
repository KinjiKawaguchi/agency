import { render, screen } from '@testing-library/react'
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

  it('asks for the drawings and is drawn while they are still on their way', async () => {
    vi.mocked(fetchPageIcons).mockReturnValue(new Promise(() => undefined))
    draw()
    expect(await screen.findByText('Hello')).toBeInTheDocument()
    expect(fetchPageIcons).toHaveBeenCalledTimes(1)
  })

  it('is drawn where the drawings do not come, and nothing says that it was not loaded', async () => {
    vi.mocked(fetchPageIcons).mockRejectedValue(new Error('gone'))
    draw()
    expect(await screen.findByText('Hello')).toBeInTheDocument()
    expect(screen.queryByRole('alert')).not.toBeInTheDocument()
  })
})
