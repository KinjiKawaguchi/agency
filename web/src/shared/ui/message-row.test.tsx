import { render, screen } from '@testing-library/react'
import { MessageRow, OthersWords, OwnWords } from './message-row'

const row = () => document.querySelector('[data-slot="message"]') as HTMLElement
const head = () => document.querySelector('[data-slot="message-head"]') as HTMLElement
const time = <time dateTime="2026-01-01T00:00:00Z">2 minutes ago</time>

describe('a message', () => {
  it('stands at the side of whoever wrote it', () => {
    const { rerender } = render(<MessageRow isMine who="You">Hello</MessageRow>)
    expect(row()).toHaveAttribute('data-align', 'end')
    rerender(<MessageRow isMine={false} who="Bob">Hello</MessageRow>)
    expect(row()).toHaveAttribute('data-align', 'start')
  })

  it('says who and when to a screen reader alone, unless its head is asked for', () => {
    const { rerender } = render(<MessageRow isMine={false} who="Bob" facts={time}>Hello</MessageRow>)
    expect(head()).toHaveClass('sr-only')
    expect(head()).toHaveTextContent('Bob 2 minutes ago')
    rerender(<MessageRow isMine={false} isHeadSeen who="Bob" facts={time}>Hello</MessageRow>)
    expect(screen.getByText('Bob').closest('.sr-only')).toBeNull()
    expect(screen.getByText('2 minutes ago').closest('.sr-only')).toBeNull()
  })

  it('shows no name over the reader’s own, whose side says it, and still tells a screen reader', () => {
    render(<MessageRow isMine isHeadSeen who="You" facts={time}>Hello</MessageRow>)
    expect(screen.getByText('You')).toHaveClass('sr-only')
    expect(screen.getByText('2 minutes ago').closest('.sr-only')).toBeNull()
  })

  it('shows what stands beside the name even where the name is for a screen reader alone', () => {
    render(<MessageRow isMine={false} who="Bob" facts={time} beside={<em>Written again</em>}>Hello</MessageRow>)
    expect(screen.getByText('Written again').closest('.sr-only')).toBeNull()
    expect(screen.getByText('Bob').closest('.sr-only')).not.toBeNull()
    expect(screen.getByText('2 minutes ago').compareDocumentPosition(screen.getByText('Written again'))).toBe(Node.DOCUMENT_POSITION_FOLLOWING)
  })
})

describe('the words of a message', () => {
  it('are in a bubble where they are the reader’s own, paler while they wait, with the mark of it beside the bubble', () => {
    const { rerender } = render(<OwnWords text={'One\nTwo'} />)
    const words = document.querySelector('[data-slot="own-words"]') as HTMLElement
    expect(words.querySelector('[data-slot="bubble"]')).toHaveAttribute('data-variant', 'secondary')
    expect(words.querySelector('.message-text')?.textContent).toBe('One\nTwo')
    expect(words).not.toHaveAttribute('data-waiting')
    rerender(<OwnWords text="One" waiting="queued" beside={<em>Waits</em>} />)
    expect(words).toHaveAttribute('data-waiting', 'queued')
    expect(screen.getByText('Waits').closest('[data-slot="bubble"]')).toBeNull()
  })

  it('are in no bubble where they are another’s: a text keeps its lines, what the page made of one has its own', () => {
    const { rerender } = render(<OthersWords>{'One\nTwo'}</OthersWords>)
    const bubble = document.querySelector('[data-slot="bubble"]') as HTMLElement
    expect(bubble).toHaveAttribute('data-variant', 'ghost')
    expect(bubble.querySelector('.message-text')?.textContent).toBe('One\nTwo')
    rerender(<OthersWords className="reply"><p>One</p></OthersWords>)
    expect(bubble.querySelector('.message-text')).toBeNull()
    expect(bubble.querySelector('.reply p')).toHaveTextContent('One')
  })

  it('are text, whatever is written in them', () => {
    render(<><OwnWords text="<b>mine</b>" /><OthersWords>{'<b>theirs</b>'}</OthersWords></>)
    expect(document.querySelector('b')).toBeNull()
  })
})
