import { render, screen } from '@testing-library/react'
import { I18nProvider } from '@/i18n'
import * as here from '@/shared/lib/browserHere'
import { HowToAllow } from './HowToAllow'

const shownIn = (browser: here.BrowserHere) => {
  vi.spyOn(here, 'browserHere').mockReturnValue(browser)
  return render(
    <I18nProvider>
      <HowToAllow />
    </I18nProvider>,
  )
}
afterEach(() => vi.restoreAllMocks())

describe('how to let this site send notifications again', () => {
  it.each(['chrome', 'edge'] as const)('shows where to press in %s, with this site’s own address', (browser) => {
    const { container } = shownIn(browser)
    expect(screen.getByRole('img', { name: /^Pressing the icon at the left of the address/ })).toBeInTheDocument()
    expect(container.querySelector('.allow-bar')).toHaveTextContent(window.location.host)
    expect(screen.getAllByRole('listitem').map((one) => one.textContent)).toEqual(['Press the icon at the left of the address', 'Turn on “Notifications”'])
  })

  it('names the place in Safari’s settings, and says it in words that hold for any other browser', () => {
    const { container, unmount } = shownIn('safari')
    expect(container).toHaveTextContent('In Safari, open Settings, then Websites, then Notifications')
    unmount()
    expect(shownIn('other').container).toHaveTextContent('Set the notifications of this site to “Allow” in the browser’s settings.')
    expect(screen.queryByRole('img')).not.toBeInTheDocument()
  })
})
