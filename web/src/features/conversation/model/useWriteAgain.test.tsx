import { renderHook } from '@testing-library/react'
import { useWriteAgain } from './useWriteAgain'
import { onWriteAgain } from './writeAgain'

const again = { org: 'acme', team: 'app', talkWith: 'lead', text: 'Stop the release.' }

/** The row of a message, and what it was told. */
const row = () => {
  const taken = vi.fn()
  return { taken, ...renderHook(() => useWriteAgain(again, taken)) }
}

/** A box of the conversation with `talkWith`, from now on. */
const boxOf = (talkWith: string) => {
  const words: string[] = []
  const stop = onWriteAgain((one) => one.talkWith === talkWith && words.push(one.text) > 0)
  onTestFinished(stop)
  return words
}

describe('the press that gives the words of a message back', () => {
  it('gives them at once to a box that is there, each time', () => {
    const words = boxOf('lead')
    const { result, taken } = row()
    result.current()
    expect([words, taken.mock.calls.length]).toEqual([[again.text], 1])
    result.current()
    expect([words, taken.mock.calls.length]).toEqual([[again.text, again.text], 2])
  })

  it('gives them once to the box that comes after it, however often it was pressed, and says so only then', () => {
    const { result, taken } = row()
    result.current()
    result.current()
    expect(boxOf('someone-else')).toEqual([])
    expect(taken).not.toHaveBeenCalled()
    expect(boxOf('lead')).toEqual([again.text])
    expect(taken).toHaveBeenCalledOnce()
    expect(boxOf('lead')).toEqual([])
  })

  it('gives nothing to a box that comes once the row is gone', () => {
    const { result, taken, unmount } = row()
    result.current()
    unmount()
    expect(boxOf('lead')).toEqual([])
    expect(taken).not.toHaveBeenCalled()
  })
})
