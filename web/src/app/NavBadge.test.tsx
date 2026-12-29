import { render } from '@testing-library/react'
import { NavBadge } from './NavBadge'

const text = (container: HTMLElement): string | null => container.querySelector('.nav-count')?.textContent ?? null

describe('the badge of an entry', () => {
  it('is a placeholder with no text while the count is asked, and shows no 0', () => {
    const { container } = render(<NavBadge count={{ status: 'loading' }} />)
    expect(container.querySelector('.nav-count.skeleton-count')?.textContent).toBe('')
  })

  it('writes the number, and "99+" above 99, and nothing for 0', () => {
    expect(text(render(<NavBadge count={{ status: 'known', count: 7 }} />).container)).toBe('7')
    expect(text(render(<NavBadge count={{ status: 'known', count: 99 }} />).container)).toBe('99')
    expect(text(render(<NavBadge count={{ status: 'known', count: 120 }} />).container)).toBe('99+')
    expect(text(render(<NavBadge count={{ status: 'known', count: 0 }} />).container)).toBeNull()
  })

  it('is a mark with no number when the count cannot be read, and lies over the entry in every state, so that it takes no room', () => {
    const { container } = render(<NavBadge count={{ status: 'unreadable' }} />)
    expect(container.querySelector('.nav-unreadable')?.textContent).toBe('')
    for (const count of [{ status: 'loading' }, { status: 'unreadable' }, { status: 'known', count: 120 }] as const) {
      expect(render(<NavBadge count={count} />).container.querySelector('.nav-count')).toHaveClass('absolute')
    }
  })

  it('hides every badge from assistive technology: the entry carries the words', () => {
    for (const count of [{ status: 'loading' }, { status: 'unreadable' }, { status: 'known', count: 3 }] as const) {
      expect(render(<NavBadge count={count} />).container.querySelector('.nav-count')?.getAttribute('aria-hidden')).toBe('true')
    }
  })
})
