// @vitest-environment jsdom
import { act, renderHook } from '@testing-library/react'
import { HELD_MS, useHeldBack, type Sent } from './useHeldBack'

beforeEach(() => vi.useFakeTimers())
afterEach(() => vi.useRealTimers())

const A = { key: 'a' }
const B = { key: 'b' }

function held(answer: () => Promise<Sent> = () => Promise.resolve({ isSent: true })) {
  const send = vi.fn((_choice: { key: string }) => answer())
  const onLeft = vi.fn()
  const { result, unmount } = renderHook(() => useHeldBack({ send, onLeft, onFailedAfterLeave: vi.fn() }))
  const pass = (ms: number) => act(() => vi.advanceTimersByTimeAsync(ms))
  return { send, onLeft, result, unmount, pass }
}

describe('a choice that is held back', () => {
  it('is sent once its five seconds are over, and not a moment before', async () => {
    const { send, result, pass } = held()
    act(() => result.current.hold(A))
    expect(result.current.held).toEqual([A])
    await pass(4999)
    expect(send).not.toHaveBeenCalled()
    await pass(1)
    expect(send).toHaveBeenCalledExactlyOnceWith(A)
    expect(result.current).toMatchObject({ held: [], sending: [], failed: undefined })
    await pass(HELD_MS * 2)
    expect(send).toHaveBeenCalledOnce()
  })

  it('is never sent once it was taken back', async () => {
    const { send, result, pass } = held()
    act(() => result.current.hold(A))
    await pass(4999)
    let back: unknown
    act(() => void (back = result.current.undo()))
    expect(back).toBe(A)
    expect(result.current.held).toEqual([])
    await pass(HELD_MS * 2)
    expect(send).not.toHaveBeenCalled()
  })

  it('has its own five seconds, whatever is chosen after it', async () => {
    const { send, result, pass } = held()
    act(() => result.current.hold(A))
    await pass(2000)
    act(() => result.current.hold(B))
    expect(send).not.toHaveBeenCalled()
    await pass(3000)
    expect(send.mock.calls).toEqual([[A]])
    expect(result.current.held).toEqual([B])
    await pass(2000)
    expect(send.mock.calls).toEqual([[A], [B]])
  })

  it('is taken back newest first', async () => {
    const { send, result, pass } = held()
    act(() => result.current.hold(A))
    act(() => result.current.hold(B))
    act(() => void result.current.undo())
    expect(result.current.held).toEqual([A])
    act(() => void result.current.undo())
    let none: unknown = A
    act(() => void (none = result.current.undo()))
    expect(none).toBeUndefined()
    await pass(HELD_MS)
    expect(send).not.toHaveBeenCalled()
  })

  it('starts its five seconds anew where the same request is chosen for again', async () => {
    const { send, result, pass } = held()
    act(() => result.current.hold(A))
    await pass(4000)
    act(() => void result.current.undo())
    const other = { key: 'a', choice: 'other' }
    act(() => result.current.hold(other))
    await pass(4000)
    expect(send).not.toHaveBeenCalled()
    await pass(1000)
    expect(send).toHaveBeenCalledExactlyOnceWith(other)
  })

  it('is not sent where the screen goes away before, and is told as unsent', async () => {
    const { send, onLeft, result, unmount, pass } = held()
    act(() => result.current.hold(A))
    act(() => result.current.hold(B))
    unmount()
    expect(onLeft).toHaveBeenCalledExactlyOnceWith([A, B])
    await pass(HELD_MS * 2)
    expect(send).not.toHaveBeenCalled()
  })

  it('is not told as unsent where it was sent or taken back', async () => {
    const { onLeft, result, unmount, pass } = held()
    act(() => result.current.hold(A))
    await pass(HELD_MS)
    act(() => result.current.hold(B))
    act(() => void result.current.undo())
    unmount()
    expect(onLeft).not.toHaveBeenCalled()
  })

  it('stays to be sent again where it could not be, and goes at once then', async () => {
    const answers: Sent[] = [{ isSent: false, why: 'no key', canSendAgain: true }, { isSent: true }]
    const { send, result, pass } = held(() => Promise.resolve(answers.shift() as Sent))
    act(() => result.current.hold(A))
    await pass(HELD_MS)
    expect(result.current.failed).toEqual({ choice: A, why: 'no key', canSendAgain: true })
    let sent: unknown
    await act(async () => void (sent = result.current.again()))
    expect(sent).toBe(A)
    expect(send).toHaveBeenCalledTimes(2)
    expect(result.current.failed).toBeUndefined()
  })

  it('is not sent again where its request is no longer what it was chosen for', async () => {
    const { send, result, pass } = held(() => Promise.resolve({ isSent: false, why: 'changed', canSendAgain: false }))
    act(() => result.current.hold(A))
    await pass(HELD_MS)
    let sent: unknown = A
    await act(async () => void (sent = result.current.again()))
    expect(sent).toBeUndefined()
    expect(send).toHaveBeenCalledOnce()
    expect(result.current.failed).toMatchObject({ why: 'changed' })
  })

  it('cannot be taken back while it is being signed', async () => {
    let end: (sent: Sent) => void = () => undefined
    const { result, pass } = held(() => new Promise((resolve) => (end = resolve)))
    act(() => result.current.hold(A))
    await pass(HELD_MS)
    expect(result.current).toMatchObject({ held: [], sending: [A] })
    let back: unknown = A
    act(() => void (back = result.current.undo()))
    expect(back).toBeUndefined()
    await act(async () => end({ isSent: true }))
    expect(result.current.sending).toEqual([])
  })
})
