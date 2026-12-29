import { servedBuild } from './servedBuild'

const TOKEN = 'the-write-token-of-the-page'
const pageOf = (...sources: string[]) =>
  `<!doctype html><html><head><meta name="agency-token" content="${TOKEN}">${sources.map((source) => `<script type="module" crossorigin src="${source}"></script>`).join('')}</head><body></body></html>`
const answer = (body: string, status = 200) => new Response(body, { status, headers: { 'content-type': 'text/html' } })
const node = (...sources: string[]) => vi.fn<typeof fetch>().mockImplementation(() => Promise.resolve(answer(pageOf(...sources))))

/** The tab's own page starts from these files. */
function runningBuild(...sources: string[]): void {
  for (const source of sources) {
    const script = document.createElement('script')
    script.type = 'module'
    script.setAttribute('src', source)
    document.head.append(script)
  }
}

afterEach(() => {
  document.head.querySelectorAll('script[src^="/assets/"]').forEach((script) => script.remove())
  vi.unstubAllGlobals()
  vi.restoreAllMocks()
})

describe('which build the node serves', () => {
  it('asks for the page anew, past what the browser keeps, for no longer than a few seconds, and follows no redirect', async () => {
    runningBuild('/assets/index-aaa.js')
    const fetched = node('/assets/index-aaa.js')
    vi.stubGlobal('fetch', fetched)
    const limit = vi.spyOn(AbortSignal, 'timeout')
    expect(await servedBuild()).toBe('same')
    expect(fetched).toHaveBeenCalledWith('/', expect.objectContaining({ cache: 'no-store', credentials: 'same-origin', redirect: 'error' }))
    expect(limit).toHaveBeenCalledWith(5000)
    expect(fetched.mock.calls[0]?.[1]?.signal).toBe(limit.mock.results[0]?.value)
  })

  it('is newer where the page served now starts from another file', async () => {
    runningBuild('/assets/index-aaa.js')
    vi.stubGlobal('fetch', node('/assets/index-bbb.js'))
    expect(await servedBuild()).toBe('newer')
  })

  it('is asked once by those who ask while the answer is on its way, and anew afterwards', async () => {
    runningBuild('/assets/index-aaa.js')
    const fetched = node('/assets/index-aaa.js')
    vi.stubGlobal('fetch', fetched)
    expect(await Promise.all([servedBuild(), servedBuild()])).toEqual(['same', 'same'])
    expect(fetched).toHaveBeenCalledTimes(1)
    await servedBuild()
    expect(fetched).toHaveBeenCalledTimes(2)
  })

  it.each([
    ['no connection', () => Promise.reject(new TypeError('Failed to fetch'))],
    ['too long', () => Promise.reject(new DOMException('timed out', 'TimeoutError'))],
  ])('is silent where nothing answers: %s', async (_what, answered) => {
    runningBuild('/assets/index-aaa.js')
    vi.stubGlobal('fetch', vi.fn().mockImplementation(answered))
    expect(await servedBuild()).toBe('silent')
  })

  it.each([
    ['refuses', () => Promise.resolve(answer(pageOf('/assets/index-bbb.js'), 500))],
    ['is not a built page', () => Promise.resolve(answer('<!doctype html><title>Sign in</title>'))],
    ['starts from several files', () => Promise.resolve(answer(pageOf('/assets/index-bbb.js', '/assets/other-ccc.js')))],
    ['is cut off', () => Promise.resolve({ ok: true, text: () => Promise.reject(new TypeError('cut off')) } as unknown as Response)],
  ])('tells no build, and never a newer one, where the answer %s', async (_what, answered) => {
    runningBuild('/assets/index-aaa.js')
    vi.stubGlobal('fetch', vi.fn().mockImplementation(answered))
    expect(await servedBuild()).toBe('unreadable')
  })

  it.each([
    ['none', []],
    ['several', ['/assets/index-aaa.js', '/assets/other-ccc.js']],
  ])('tells no build where the tab’s own page starts from %s', async (_what, sources) => {
    runningBuild(...sources)
    vi.stubGlobal('fetch', node('/assets/index-bbb.js'))
    expect(await servedBuild()).toBe('unreadable')
  })

  it('leaves nothing of the page it read, with its write token, on the screen or in the console', async () => {
    runningBuild('/assets/index-aaa.js')
    vi.stubGlobal('fetch', node('/assets/index-bbb.js'))
    const said = (['log', 'info', 'warn', 'error', 'debug'] as const).map((level) => vi.spyOn(console, level).mockImplementation(() => undefined))
    expect(await servedBuild()).toBe('newer')
    expect(said.flatMap((spy) => spy.mock.calls)).toEqual([])
    expect(document.documentElement.outerHTML).not.toContain(TOKEN)
  })
})
