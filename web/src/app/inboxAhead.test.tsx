import { fetchInbox } from '@/pages/inbox'
import { askForInbox, opensInbox } from './inboxAhead'

vi.mock('@/pages/inbox', () => ({ fetchInbox: vi.fn(() => Promise.reject(new Error('The connection is gone'))) }))

const asked = vi.mocked(fetchInbox)
const openAt = (path: string, readyState: DocumentReadyState): void => {
  window.history.replaceState(null, '', path)
  vi.spyOn(document, 'readyState', 'get').mockReturnValue(readyState)
}

// In braces: what a hook gives back is run after the test.
beforeEach(() => {
  asked.mockClear()
})
afterEach(() => {
  // A test that asked for the inbox on another page left a listener for this, which would answer the load of the next test.
  window.dispatchEvent(new Event('load'))
  vi.restoreAllMocks()
})

describe('the addresses that open the inbox', () => {
  it.each(['/', '/desk', '/desk/'])('%s does', (path) => expect(opensInbox(path)).toBe(true))
  it.each(['/settings', '/org/acme/dev', '/talk', '/desktop', '/claim'])('%s does not', (path) => expect(opensInbox(path)).toBe(false))
})

describe('the inbox, asked for before it is drawn', () => {
  it.each(['/', '/desk?item=acme:app:r-1'])('is fetched at once when the page is opened at %s', (path) => {
    openAt(path, 'interactive')
    askForInbox()
    expect(asked).toHaveBeenCalledTimes(1)
  })

  it('is fetched once the page has loaded when another page is opened, and not before', () => {
    openAt('/settings', 'interactive')
    askForInbox()
    expect(asked).not.toHaveBeenCalled()
    window.dispatchEvent(new Event('load'))
    expect(asked).toHaveBeenCalledTimes(1)
  })

  it('is fetched at once when another page has loaded already', () => {
    openAt('/settings', 'complete')
    askForInbox()
    expect(asked).toHaveBeenCalledTimes(1)
  })

  it('is told as over when its fetch has failed, so that the first drawing goes on', async () => {
    openAt('/desk', 'interactive')
    await expect(askForInbox()).resolves.toBeUndefined()
  })

  it('holds back no drawing of another page', async () => {
    openAt('/settings', 'interactive')
    await expect(askForInbox()).resolves.toBeUndefined()
    expect(asked).not.toHaveBeenCalled()
  })
})
