import { fireEvent, render, screen } from '@testing-library/react'
import { I18nProvider } from '../../i18n'
import { lazyPage } from './lazyPage'

// The page remembers that the build tool said a file is gone for as long as the module lives (until the tab is reloaded), so this is its own file, with its own module: in the
// file of the other tests it would turn every later failure into "a new version may have been installed".
function Greeting({ name }: { name: string }) {
  return <p>Hello, {name}</p>
}

describe('a page whose file the build tool says is gone', () => {
  it('says a new version may have been installed at once, with the way to reload, and not to try again', async () => {
    const load = vi.fn<() => Promise<{ default: typeof Greeting }>>().mockRejectedValue(new Error('x'))
    vi.spyOn(console, 'error').mockImplementation(() => undefined)
    const Page = lazyPage(load)
    render(
      <I18nProvider initial="en">
        <Page name="Alice" />
      </I18nProvider>,
    )
    window.dispatchEvent(new Event('vite:preloadError'))
    expect(await screen.findByText(/A new version of Agency may have been installed/)).toBeInTheDocument()
    const reload = vi.fn()
    Object.defineProperty(window, 'location', { configurable: true, value: { ...window.location, reload } })
    fireEvent.click(screen.getByRole('button', { name: 'Reload' }))
    expect(reload).toHaveBeenCalledTimes(1)
    expect(screen.queryByRole('button', { name: 'Try again' })).not.toBeInTheDocument()
    vi.restoreAllMocks()
  })
})
