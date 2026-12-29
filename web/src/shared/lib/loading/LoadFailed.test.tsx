import { act, fireEvent, render, screen } from '@testing-library/react'
import { I18nProvider } from '../../../i18n'
import { lazyPage } from '../lazyPage'
import { servedBuild, type Served } from './servedBuild'

vi.mock('./servedBuild', () => ({ servedBuild: vi.fn() }))
// What is said once the last try has failed: that files are asked for again by themselves before is in askAgain.test.ts and lazyPage.test.tsx.
vi.mock('./askAgain', () => ({ askAgain: (load: () => Promise<unknown>) => load() }))

function Greeting({ name }: { name: string }) {
  return <p>Hello, {name}</p>
}

const gone = () => Promise.reject(new TypeError('Failed to fetch dynamically imported module'))
const draw = (load: () => Promise<{ default: typeof Greeting }>, locale: 'en' | 'ja' = 'en') => {
  const Page = lazyPage(load)
  return render(
    <I18nProvider initial={locale}>
      <Page name="Alice" />
    </I18nProvider>,
  )
}
const press = async (name: string) => fireEvent.click(await screen.findByRole('button', { name }))

describe('a screen whose files did not come', () => {
  let reload: ReturnType<typeof vi.fn>
  const original = window.location
  const serves = (served: Served) => vi.mocked(servedBuild).mockResolvedValue(served)

  beforeEach(() => {
    vi.spyOn(console, 'error').mockImplementation(() => undefined)
    reload = vi.fn()
    Object.defineProperty(window, 'location', { configurable: true, value: { ...original, reload } })
    vi.mocked(servedBuild).mockReset()
  })
  afterEach(() => {
    Object.defineProperty(window, 'location', { configurable: true, value: original })
    vi.restoreAllMocks()
  })

  it('keeps the shape of the screen until the node has answered, and says one thing from then on', async () => {
    let answer: (served: Served) => void = () => undefined
    vi.mocked(servedBuild).mockReturnValue(new Promise((resolve) => (answer = resolve)))
    draw(vi.fn(gone))
    await act(async () => { await new Promise((resolve) => setTimeout(resolve, 0)) })
    expect(screen.getByText('Loading…')).toBeInTheDocument()
    expect(screen.queryByRole('alert')).not.toBeInTheDocument()
    expect(screen.queryByRole('button')).not.toBeInTheDocument()
    await act(async () => answer('newer'))
    expect(screen.getByRole('alert')).toHaveTextContent('A new version is installed.')
    expect(screen.queryByText('Loading…')).not.toBeInTheDocument()
  })

  it.each([
    ['same', 'This page could not be loaded.'],
    ['unreadable', 'This page could not be loaded.'],
    ['silent', 'Cannot connect to the home node.'],
  ] as const)('where the node is found %s, says "%s" and loads again in place', async (served, line) => {
    serves(served)
    const load = vi.fn<() => Promise<{ default: typeof Greeting }>>().mockImplementationOnce(gone).mockResolvedValue({ default: Greeting })
    draw(load)
    expect(await screen.findByRole('alert')).toHaveTextContent(line)
    expect(screen.queryByRole('button', { name: 'Reload' })).not.toBeInTheDocument()
    await press('Load again')
    expect(await screen.findByText('Hello, Alice')).toBeInTheDocument()
    expect(load).toHaveBeenCalledTimes(2)
    expect(reload).not.toHaveBeenCalled()
  })

  it('says that a new version is installed where the node serves another build, and offers only to reload', async () => {
    serves('newer')
    draw(vi.fn(gone))
    expect(await screen.findByText('A new version is installed.')).toBeInTheDocument()
    expect(screen.queryByRole('button', { name: 'Load again' })).not.toBeInTheDocument()
    expect(reload).not.toHaveBeenCalled()
    await press('Reload')
    expect(reload).toHaveBeenCalledTimes(1)
  })

  it('loads the whole page at a press after a second failure where the node serves the same build: the browser may keep the failure', async () => {
    serves('same')
    const load = vi.fn(gone)
    draw(load)
    await press('Load again')
    await screen.findByRole('button', { name: 'Load again' })
    expect(reload).not.toHaveBeenCalled()
    await press('Load again')
    expect(reload).toHaveBeenCalledTimes(1)
    expect(load).toHaveBeenCalledTimes(2)
  })

  it.each(['unreadable', 'silent'] as const)('never loads the whole page where the node is found %s, however often it fails: what is open would go with it', async (served) => {
    serves(served)
    const load = vi.fn(gone)
    draw(load)
    for (let tried = 1; tried <= 3; tried += 1) await press('Load again')
    await screen.findByRole('button', { name: 'Load again' })
    expect(reload).not.toHaveBeenCalled()
    expect(load).toHaveBeenCalledTimes(4)
  })

  it('is said the same after a fetch made ahead of time has failed', async () => {
    serves('same')
    window.dispatchEvent(new Event('vite:preloadError'))
    draw(vi.fn(gone))
    expect(await screen.findByRole('alert')).toHaveTextContent('This page could not be loaded.')
    expect(screen.queryByText('A new version is installed.')).not.toBeInTheDocument()
  })

  it.each([
    ['same', 'このページを読み込めませんでした。', 'もう一度読み込む'],
    ['silent', 'ホームノードに接続できません。', 'もう一度読み込む'],
    ['newer', '新しいバージョンが入りました。', '再読み込み'],
  ] as const)('says it in Japanese where the node is found %s', async (served, line, button) => {
    serves(served)
    draw(vi.fn(gone), 'ja')
    expect(await screen.findByText(line)).toBeInTheDocument()
    expect(screen.getByRole('button', { name: button })).toBeInTheDocument()
  })
})
