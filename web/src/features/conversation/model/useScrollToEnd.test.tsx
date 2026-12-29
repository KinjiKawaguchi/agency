import { render } from '@testing-library/react'
import { useRef, type CSSProperties } from 'react'
import { afterEach, describe, expect, it } from 'vitest'
import { useScrollToEnd } from './useScrollToEnd'

// What the conversation is scrolled in: its own pane when that scrolls by itself (a wide screen), else the page (a phone).

function Chat({ overflow }: { overflow: CSSProperties['overflowY'] }) {
  const content = useRef<HTMLDivElement>(null)
  useScrollToEnd(1, true, content, () => true, 'chat')
  return (
    <div data-testid="pane" style={{ overflowY: overflow }}>
      <div>
        <div ref={content} />
      </div>
    </div>
  )
}

const tall = (element: Element): void => {
  Object.defineProperty(element, 'scrollHeight', { configurable: true, value: 4000 })
}

afterEach(() => {
  delete (document.documentElement as { scrollHeight?: number }).scrollHeight
  document.documentElement.scrollTop = 0
})

describe('useScrollToEnd', () => {
  for (const overflow of ['auto', 'scroll'] as const) {
    it(`takes the pane around the conversation to its end when the pane scrolls by itself (overflow ${overflow}), and leaves the page where it is`, () => {
      tall(document.documentElement)
      tall(HTMLDivElement.prototype)
      const { getByTestId } = render(<Chat overflow={overflow} />)
      expect(getByTestId('pane').scrollTop).toBe(4000)
      expect(document.documentElement.scrollTop).toBe(0)
      delete (HTMLDivElement.prototype as { scrollHeight?: number }).scrollHeight
    })
  }

  it('takes the page to its end when nothing around the conversation scrolls by itself', () => {
    tall(document.documentElement)
    const { getByTestId } = render(<Chat overflow="hidden" />)
    expect(document.documentElement.scrollTop).toBe(4000)
    expect(getByTestId('pane').scrollTop).toBe(0)
  })
})
