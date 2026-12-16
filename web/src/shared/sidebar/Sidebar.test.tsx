import { fireEvent, render, screen } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import type { ReactNode } from 'react'
import { I18nProvider } from '../../i18n'
import { Sidebar } from './Sidebar'
import { SIDEBARS } from './sidebars'
import { keyOf } from './sidebarStore'
import type { SidebarSpec } from './sidebarState'
import { useSidebar } from './useSidebar'

const SPEC: SidebarSpec = SIDEBARS.inbox

function Kept({ folded, hasOwnHide }: { folded?: ReactNode; hasOwnHide?: boolean }) {
  const sidebar = useSidebar(SPEC)
  return (
    <Sidebar sidebar={sidebar} id="the-side" folded={folded} hasOwnHide={hasOwnHide}>
      <p>What the sidebar holds</p>
    </Sidebar>
  )
}

const Harness = (props: { folded?: ReactNode; hasOwnHide?: boolean }) => (
  <I18nProvider initial="en">
    <Kept {...props} />
  </I18nProvider>
)

const kept = (): unknown => JSON.parse(window.localStorage.getItem(keyOf(SPEC.name)) ?? 'null')
const edge = (): HTMLElement => screen.getByRole('separator', { name: 'Width of the list' })
const widthOf = (): string | undefined => document.getElementById('the-side')?.style.getPropertyValue('--sidebar-w')

beforeEach(() => {
  window.innerWidth = 2000
})

describe('a sidebar', () => {
  it('is shown at its initial width by a browser that kept nothing, with an edge that says its width and range', () => {
    render(<Harness />)
    expect(screen.getByText('What the sidebar holds')).toBeVisible()
    expect(widthOf()).toBe('224px')
    expect(edge()).toHaveAttribute('aria-valuenow', '224')
    expect(edge()).toHaveAttribute('aria-valuemin', '180')
    expect(edge()).toHaveAttribute('aria-valuemax', '420')
    expect(edge()).toHaveAttribute('aria-controls', 'the-side')
    expect(edge()).toHaveAttribute('aria-orientation', 'vertical')
  })

  it('is made wider and narrower with the keys on its edge, and keeps the width', async () => {
    const user = userEvent.setup()
    render(<Harness />)
    edge().focus()
    await user.keyboard('{ArrowRight}{ArrowRight}')
    expect(edge()).toHaveAttribute('aria-valuenow', '256')
    expect(widthOf()).toBe('256px')
    expect(kept()).toEqual({ hidden: false, width: 256 })
    await user.keyboard('{ArrowLeft}')
    expect(kept()).toEqual({ hidden: false, width: 240 })
    await user.keyboard('{End}')
    expect(kept()).toEqual({ hidden: false, width: 420 })
    await user.keyboard('{Home}')
    expect(kept()).toEqual({ hidden: false, width: 180 })
  })

  it('is made wider by dragging its edge, by as far as it is dragged, and stops when it is let go', () => {
    render(<Harness />)
    fireEvent.pointerDown(edge(), { button: 0, clientX: 224, pointerId: 1 })
    fireEvent.pointerMove(edge(), { clientX: 300, pointerId: 1 })
    expect(widthOf()).toBe('300px')
    fireEvent.pointerMove(edge(), { clientX: 330, pointerId: 1 })
    fireEvent.pointerUp(edge(), { clientX: 330, pointerId: 1 })
    expect(kept()).toEqual({ hidden: false, width: 330 })
    fireEvent.pointerMove(edge(), { clientX: 400, pointerId: 1 })
    expect(kept()).toEqual({ hidden: false, width: 330 })
  })

  it('is not dragged by a button other than the main one', () => {
    render(<Harness />)
    fireEvent.pointerDown(edge(), { button: 2, clientX: 224, pointerId: 1 })
    fireEvent.pointerMove(edge(), { clientX: 300, pointerId: 1 })
    expect(widthOf()).toBe('224px')
  })

  it('hides to a strip at its edge with its button, shows again from the strip, and keeps whether it is hidden', async () => {
    const user = userEvent.setup()
    render(<Harness />)
    await user.click(screen.getByRole('button', { name: 'Hide the list' }))
    expect(screen.queryByText('What the sidebar holds')).toBeNull()
    expect(screen.queryByRole('separator')).toBeNull()
    expect(kept()).toEqual({ hidden: true, width: 224 })
    const show = screen.getByRole('button', { name: 'Show the list' })
    expect(show).toHaveAttribute('aria-expanded', 'false')
    await user.click(show)
    expect(screen.getByText('What the sidebar holds')).toBeVisible()
    expect(kept()).toEqual({ hidden: false, width: 224 })
  })

  it('hides with Enter on its edge', async () => {
    const user = userEvent.setup()
    render(<Harness />)
    edge().focus()
    await user.keyboard('{Enter}')
    expect(screen.queryByText('What the sidebar holds')).toBeNull()
    expect(kept()).toEqual({ hidden: true, width: 224 })
  })

  it('shows its own folded form in place of the strip, and nothing when that is nothing', async () => {
    window.localStorage.setItem(keyOf(SPEC.name), JSON.stringify({ hidden: true, width: 224 }))
    const { unmount } = render(<Harness folded={<p>Folded</p>} />)
    expect(screen.getByText('Folded')).toBeVisible()
    expect(screen.queryByRole('button', { name: 'Show the list' })).toBeNull()
    unmount()
    render(<Harness folded={null} />)
    expect(screen.queryByText('What the sidebar holds')).toBeNull()
    expect(screen.queryByRole('button')).toBeNull()
  })

  it('has no button of its own to hide it when its head has one', () => {
    render(<Harness hasOwnHide />)
    expect(screen.queryByRole('button', { name: 'Hide the list' })).toBeNull()
    expect(edge()).toBeInTheDocument()
  })

  it('is read back as it was left', () => {
    window.localStorage.setItem(keyOf(SPEC.name), JSON.stringify({ hidden: false, width: 333 }))
    render(<Harness />)
    expect(widthOf()).toBe('333px')
  })

  it('kept wider than the window allows is drawn as wide as the window allows', () => {
    window.localStorage.setItem(keyOf(SPEC.name), JSON.stringify({ hidden: false, width: 400 }))
    window.innerWidth = 800
    render(<Harness />)
    expect(widthOf()).toBe('320px')
    expect(edge()).toHaveAttribute('aria-valuemax', '320')
  })

  it('kept as something that cannot be read is shown at its initial width', () => {
    window.localStorage.setItem(keyOf(SPEC.name), '{not json')
    render(<Harness />)
    expect(widthOf()).toBe('224px')
    expect(screen.getByText('What the sidebar holds')).toBeVisible()
  })

  it('still hides and resizes in a browser that keeps nothing, until the page is closed', async () => {
    const user = userEvent.setup()
    const refuse = vi.spyOn(Storage.prototype, 'setItem').mockImplementation(() => {
      throw new Error('refused')
    })
    const read = vi.spyOn(Storage.prototype, 'getItem').mockImplementation(() => {
      throw new Error('refused')
    })
    try {
      render(<Harness />)
      edge().focus()
      await user.keyboard('{ArrowRight}')
      expect(widthOf()).toBe('240px')
      await user.click(screen.getByRole('button', { name: 'Hide the list' }))
      expect(screen.queryByText('What the sidebar holds')).toBeNull()
    } finally {
      refuse.mockRestore()
      read.mockRestore()
    }
  })
})
