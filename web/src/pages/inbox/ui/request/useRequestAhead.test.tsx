import { renderHook } from '@testing-library/react'
import { whenIdle } from '@/shared/lib/loading'
import { deskDocument, openRequest } from './parts'
import { useRequestAhead } from './useRequestAhead'

vi.mock('@/shared/lib/loading', async (importOriginal) => ({ ...(await importOriginal<typeof import('@/shared/lib/loading')>()), whenIdle: vi.fn() }))
vi.mock('./parts', () => ({
  deskDocument: { now: () => undefined, load: vi.fn(() => Promise.resolve()) },
  openRequest: { now: () => undefined, load: vi.fn(() => Promise.resolve()) },
}))

const load = vi.mocked(openRequest.load)
const loadDocument = vi.mocked(deskDocument.load)
const callOff = vi.fn()

beforeEach(() => {
  load.mockClear()
  loadDocument.mockClear()
  callOff.mockClear()
  vi.mocked(whenIdle).mockReset().mockReturnValue(callOff)
})

describe('the files of an open request, fetched ahead', () => {
  it('are asked for at once where the page opens on one', () => {
    renderHook(() => useRequestAhead(true))
    expect(load).toHaveBeenCalledTimes(1)
    expect(loadDocument).toHaveBeenCalledTimes(1)
    expect(whenIdle).not.toHaveBeenCalled()
  })

  it('wait until the list was drawn where it opens on the list, and are not asked for once the page has gone', () => {
    const { unmount } = renderHook(() => useRequestAhead(false))
    expect(load).not.toHaveBeenCalled()
    expect(loadDocument).not.toHaveBeenCalled()
    vi.mocked(whenIdle).mock.calls[0]?.[0]()
    expect(load).toHaveBeenCalledTimes(1)
    expect(loadDocument).toHaveBeenCalledTimes(1)
    unmount()
    expect(callOff).toHaveBeenCalledTimes(1)
  })

  it('are asked for once, though a request is opened and closed after that', () => {
    const { rerender } = renderHook(({ isOneNamed }) => useRequestAhead(isOneNamed), { initialProps: { isOneNamed: false } })
    rerender({ isOneNamed: true })
    rerender({ isOneNamed: false })
    expect(whenIdle).toHaveBeenCalledTimes(1)
    expect(load).not.toHaveBeenCalled()
  })

  it('say nothing when they do not come: the request asks for them again and says it', async () => {
    const refused = Promise.reject(new TypeError('not loaded'))
    load.mockReturnValueOnce(refused)
    renderHook(() => useRequestAhead(true))
    await expect(refused).rejects.toThrow('not loaded')
  })
})
