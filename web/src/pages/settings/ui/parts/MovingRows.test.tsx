import { act, render, screen } from '@testing-library/react'
import { MovingPart, MovingRows } from './MovingRows'

const same = (word: string): string => word
const Rows = ({ words }: { words: readonly string[] }) => (
  <MovingRows label="Words" items={words} keyOf={same}>
    {(word) => <span>{word}</span>}
  </MovingRows>
)
const isShut = (word: string): boolean => screen.getByText(word).closest('[inert]') !== null

describe('the lines of a list', () => {
  beforeEach(() => vi.useFakeTimers({ toFake: ['setTimeout', 'clearTimeout', 'requestAnimationFrame', 'cancelAnimationFrame'] }))
  afterEach(() => vi.useRealTimers())

  it('stand there at once when the list is first drawn', () => {
    render(<Rows words={['a', 'b']} />)
    expect(isShut('a')).toBe(false)
    expect(isShut('b')).toBe(false)
  })

  it('come folded and open in the next frame', () => {
    const { rerender } = render(<Rows words={['a']} />)
    rerender(<Rows words={['a', 'b']} />)
    expect(isShut('b')).toBe(true)
    expect(isShut('a')).toBe(false)
    act(() => vi.advanceTimersByTime(20))
    expect(isShut('b')).toBe(false)
  })

  it('fold away when they go, out of reach at once and out of the page after it', () => {
    const { rerender } = render(<Rows words={['a', 'b']} />)
    rerender(<Rows words={['b']} />)
    expect(isShut('a')).toBe(true)
    expect(screen.getAllByRole('listitem')).toHaveLength(1)
    act(() => vi.advanceTimersByTime(1000))
    expect(screen.queryByText('a')).not.toBeInTheDocument()
    expect(screen.getByText('b')).toBeInTheDocument()
  })
})

describe('a part that is there only while it holds something', () => {
  beforeEach(() => vi.useFakeTimers({ toFake: ['setTimeout', 'clearTimeout', 'requestAnimationFrame', 'cancelAnimationFrame'] }))
  afterEach(() => vi.useRealTimers())

  it('is not in the page while it holds nothing, grows in with the first, and folds away with the last', () => {
    const { rerender } = render(<MovingPart isThere={false}>words</MovingPart>)
    expect(screen.queryByText('words')).not.toBeInTheDocument()
    rerender(<MovingPart isThere>words</MovingPart>)
    expect(isShut('words')).toBe(true)
    act(() => vi.advanceTimersByTime(20))
    expect(isShut('words')).toBe(false)
    rerender(<MovingPart isThere={false}>words</MovingPart>)
    expect(isShut('words')).toBe(true)
    act(() => vi.advanceTimersByTime(1000))
    expect(screen.queryByText('words')).not.toBeInTheDocument()
  })
})
