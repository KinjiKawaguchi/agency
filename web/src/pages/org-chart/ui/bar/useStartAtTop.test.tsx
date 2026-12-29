import { render, screen } from '@testing-library/react'
import { useStartAtTop } from './useStartAtTop'

function Pane({ opened, step = 0 }: { opened: string | undefined; step?: number }) {
  return <div ref={useStartAtTop(opened, step)} data-testid="pane" />
}

const onPhone = (isPhone: boolean) => vi.stubGlobal('matchMedia', () => ({ matches: isPhone, addEventListener: () => undefined, removeEventListener: () => undefined }))
const pane = () => screen.getByTestId('pane')

afterEach(() => {
  vi.unstubAllGlobals()
  document.documentElement.scrollTop = 0
})

describe('where a page that is opened begins', () => {
  it('is its start for another page, and the place it was left at while the same one is drawn again', () => {
    onPhone(false)
    const { rerender } = render(<Pane opened="app" />)
    pane().scrollTop = 300
    rerender(<Pane opened="app" />)
    expect(pane().scrollTop).toBe(300)
    rerender(<Pane opened="dev" />)
    expect(pane().scrollTop).toBe(0)
  })

  it('leaves the window alone on a wide screen, where the pane is what scrolls', () => {
    onPhone(false)
    const { rerender } = render(<Pane opened="app" />)
    document.documentElement.scrollTop = 300
    rerender(<Pane opened="dev" />)
    expect(document.documentElement.scrollTop).toBe(300)
  })

  it('is the start of the window on a phone, and the list that is gone back to is left where it is', () => {
    onPhone(true)
    const { rerender } = render(<Pane opened={undefined} />)
    document.documentElement.scrollTop = 300
    rerender(<Pane opened="app" />)
    expect(document.documentElement.scrollTop).toBe(0)
    document.documentElement.scrollTop = 200
    rerender(<Pane opened={undefined} />)
    expect(document.documentElement.scrollTop).toBe(200)
  })

  it('is left to the browser on a phone at a step back, and is the start again at the next step on', () => {
    onPhone(true)
    const { rerender } = render(<Pane opened="app" step={1} />)
    rerender(<Pane opened="dev" step={2} />)
    document.documentElement.scrollTop = 300
    rerender(<Pane opened="app" step={1} />)
    expect(document.documentElement.scrollTop).toBe(300)
    rerender(<Pane opened="web" step={2} />)
    expect(document.documentElement.scrollTop).toBe(0)
  })

  it('is the start of the pane at a step back too, which no browser puts back', () => {
    onPhone(false)
    const { rerender } = render(<Pane opened="dev" step={2} />)
    pane().scrollTop = 300
    rerender(<Pane opened="app" step={1} />)
    expect(pane().scrollTop).toBe(0)
  })
})
