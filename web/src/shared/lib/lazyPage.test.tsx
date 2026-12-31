import { render, screen, waitFor } from '@testing-library/react'
import { Component, type ReactElement, type ReactNode } from 'react'
import { I18nProvider } from '../../i18n'
import { lazyPage, loadOnce } from './lazyPage'

function Greeting({ name }: { name: string }) {
  return <p>Hello, {name}</p>
}

const draw = (Page: (props: { name: string }) => ReactElement, locale: 'en' | 'ja' = 'en') =>
  render(
    <I18nProvider initial={locale}>
      <Page name="Alice" />
    </I18nProvider>,
  )

describe('a page that is fetched when it is first opened', () => {
  it('is not fetched when it is stood for, only when it is first drawn', async () => {
    const load = vi.fn(() => Promise.resolve({ default: Greeting }))
    const Page = lazyPage(load)
    expect(load).not.toHaveBeenCalled()
    draw(Page)
    expect(await screen.findByText('Hello, Alice')).toBeInTheDocument()
    expect(load).toHaveBeenCalledTimes(1)
  })

  it('is a skeleton in its place while it comes, and then the page with its props', async () => {
    let arrive: (page: { default: typeof Greeting }) => void = () => undefined
    const Page = lazyPage(() => new Promise<{ default: typeof Greeting }>((resolve) => (arrive = resolve)))
    draw(Page)
    expect(screen.getByText('Loading…')).toBeInTheDocument()
    expect(document.querySelectorAll('.skeleton')).toHaveLength(2)
    expect(screen.queryByText(/Hello/)).not.toBeInTheDocument()
    arrive({ default: Greeting })
    expect(await screen.findByText('Hello, Alice')).toBeInTheDocument()
    expect(screen.queryByText('Loading…')).not.toBeInTheDocument()
    expect(document.querySelectorAll('.skeleton')).toHaveLength(0)
  })

  it('has the skeleton it names in its place, and not the common one', async () => {
    let arrive: (page: { default: typeof Greeting }) => void = () => undefined
    draw(lazyPage(() => new Promise<{ default: typeof Greeting }>((resolve) => (arrive = resolve)), () => <p>The shape of a greeting</p>))
    expect(screen.getByText('The shape of a greeting')).toBeInTheDocument()
    expect(screen.queryByText('Loading…')).not.toBeInTheDocument()
    arrive({ default: Greeting })
    expect(await screen.findByText('Hello, Alice')).toBeInTheDocument()
    expect(screen.queryByText('The shape of a greeting')).not.toBeInTheDocument()
  })

  it('is fetched once, however many times it is drawn', async () => {
    const load = vi.fn(() => Promise.resolve({ default: Greeting }))
    const Page = lazyPage(load)
    const first = draw(Page)
    await screen.findByText('Hello, Alice')
    first.unmount()
    draw(Page)
    expect(await screen.findByText('Hello, Alice')).toBeInTheDocument()
    expect(load).toHaveBeenCalledTimes(1)
  })
})

describe('a page whose files were fetched ahead', () => {
  it('is drawn at once, with no skeleton first', async () => {
    const ask = loadOnce(() => Promise.resolve({ default: Greeting }))
    const Page = lazyPage(ask)
    await ask()
    draw(Page)
    expect(screen.getByText('Hello, Alice')).toBeInTheDocument()
    expect(document.querySelectorAll('.skeleton')).toHaveLength(0)
  })

  it('keeps what was typed in it when it is drawn again after its files came while it stood open', async () => {
    let arrive: (page: { default: () => ReactElement }) => void = () => undefined
    const Page = lazyPage(loadOnce(() => new Promise<{ default: () => ReactElement }>((resolve) => (arrive = resolve))))
    const { rerender } = render(<Page />, { wrapper: ({ children }) => <I18nProvider initial="en">{children}</I18nProvider> })
    arrive({ default: () => <input aria-label="Name" /> })
    const box = await screen.findByRole('textbox', { name: 'Name' })
    rerender(<Page />)
    expect(screen.getByRole('textbox', { name: 'Name' })).toBe(box)
  })
})

describe('a load that is asked for once', () => {
  it('has what it loaded once that is here, and nothing before or after a failure', async () => {
    const load = vi.fn<() => Promise<string>>().mockRejectedValueOnce(new Error('gone')).mockResolvedValue('files')
    const ask = loadOnce(load)
    expect(ask.now()).toBeUndefined()
    await expect(ask()).rejects.toThrow('gone')
    expect(ask.now()).toBeUndefined()
    await ask()
    expect(ask.now()).toBe('files')
  })

  it('is one load for all who ask, while it comes and after', async () => {
    const load = vi.fn(() => Promise.resolve('files'))
    const ask = loadOnce(load)
    expect(load).not.toHaveBeenCalled()
    expect(ask()).toBe(ask())
    expect(await ask()).toBe('files')
    expect(load).toHaveBeenCalledTimes(1)
  })

  it('is forgotten when it fails, so that the next who asks loads again', async () => {
    const load = vi.fn<() => Promise<string>>().mockRejectedValueOnce(new Error('gone')).mockResolvedValue('files')
    const ask = loadOnce(load)
    await expect(ask()).rejects.toThrow('gone')
    expect(await ask()).toBe('files')
    expect(load).toHaveBeenCalledTimes(2)
  })
})

// What is said and offered where the files did not come is in LoadFailed.test.tsx.
describe('a page that cannot be fetched', () => {
  beforeEach(() => vi.spyOn(console, 'error').mockImplementation(() => undefined))
  afterEach(() => vi.restoreAllMocks())

  it('is asked for again by itself, with its skeleton in its place and no word of it', async () => {
    const load = vi.fn<() => Promise<{ default: typeof Greeting }>>().mockRejectedValueOnce(new Error('gone')).mockRejectedValueOnce(new Error('gone')).mockResolvedValue({ default: Greeting })
    draw(lazyPage(load))
    await waitFor(() => expect(load).toHaveBeenCalledTimes(2))
    expect(screen.getByText('Loading…')).toBeInTheDocument()
    expect(screen.queryByRole('alert')).not.toBeInTheDocument()
    expect(await screen.findByText('Hello, Alice')).toBeInTheDocument()
    expect(load).toHaveBeenCalledTimes(3)
  })

  it('is not asked for again once it is left, and is fetched anew when it is opened again', async () => {
    const load = vi.fn<() => Promise<{ default: typeof Greeting }>>().mockRejectedValueOnce(new Error('gone')).mockResolvedValue({ default: Greeting })
    const Page = lazyPage(load)
    const first = draw(Page)
    await waitFor(() => expect(load).toHaveBeenCalledTimes(1))
    first.unmount()
    // Past the first wait.
    await new Promise((resolve) => setTimeout(resolve, 600))
    expect(load).toHaveBeenCalledTimes(1)
    draw(Page)
    expect(await screen.findByText('Hello, Alice')).toBeInTheDocument()
    expect(load).toHaveBeenCalledTimes(2)
    expect(screen.queryByRole('alert')).not.toBeInTheDocument()
  })

  it('does not take a page that failed to draw for one that failed to come: it goes up to whoever catches it', async () => {
    class Catcher extends Component<{ children: ReactNode }, { message: string | null }> {
      state = { message: null as string | null }
      static getDerivedStateFromError(error: Error) {
        return { message: error.message }
      }
      render() {
        return this.state.message === null ? this.props.children : <p>caught: {this.state.message}</p>
      }
    }
    function Broken(): ReactElement {
      throw new Error('it drew badly')
    }
    const Page = lazyPage(() => Promise.resolve({ default: Broken as unknown as typeof Greeting }))
    render(
      <I18nProvider initial="en">
        <Catcher>
          <Page name="Alice" />
        </Catcher>
      </I18nProvider>,
    )
    expect(await screen.findByText('caught: it drew badly')).toBeInTheDocument()
    expect(screen.queryByRole('alert')).not.toBeInTheDocument()
  })
})

describe('the pages of the router', () => {
  it('are fetched when opened: the owner’s pages are not in the script every page loads', async () => {
    const { readFileSync } = await import('node:fs')
    const sourceOf = (file: string): string => readFileSync(`${process.cwd()}/src/${file}`, 'utf8')
    for (const [page, file] of [['UnitsPage', 'pages/org-chart/index.ts'], ['TalkPage', 'pages/talk/index.ts'], ['ConversationPage', 'pages/talk/index.ts']] as const) {
      const source = sourceOf(file)
      expect(source, page).toMatch(new RegExp(`const ${page} = lazyPage\\(\\(\\) => import\\('`))
      expect(source, `${page} is not imported as itself`).not.toMatch(new RegExp(`^import \\{[^}]*\\b${page}\\b[^}]*\\} from`, 'm'))
    }
  })
})
