import { fireEvent, render, screen } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { I18nProvider } from '../../i18n'
import { Sidebar } from './Sidebar'
import { SIDEBARS } from './sidebars'
import { keyOf } from './sidebarStore'
import type { SidebarSpec } from './sidebarState'
import { useSidebar } from './useSidebar'

/** A list that stays, and the comments of a request, which can be hidden. */
const SPEC: SidebarSpec = SIDEBARS.inbox
const HIDEABLE: SidebarSpec = SIDEBARS.drawer

function Kept({ spec }: { spec: SidebarSpec }) {
  const sidebar = useSidebar(spec)
  return (
    <Sidebar sidebar={sidebar} id="the-side">
      <p>What the sidebar holds</p>
    </Sidebar>
  )
}

const Harness = ({ spec = SPEC }: { spec?: SidebarSpec }) => (
  <I18nProvider initial="en">
    <Kept spec={spec} />
  </I18nProvider>
)

/** The comments with the button of the screen that shows them. */
function CommentsAndButton() {
  const { setHidden } = useSidebar(HIDEABLE)
  return (
    <>
      <button type="button" onClick={() => setHidden(false)}>
        Show
      </button>
      <Kept spec={HIDEABLE} />
    </>
  )
}

const ShownThenHidden = () => (
  <I18nProvider initial="en">
    <CommentsAndButton />
  </I18nProvider>
)

const keep = (spec: SidebarSpec, value: unknown): void => window.localStorage.setItem(keyOf(spec.name), JSON.stringify(value))
const kept = (spec = SPEC): unknown => JSON.parse(window.localStorage.getItem(keyOf(spec.name)) ?? 'null')
const edge = (): HTMLElement => screen.getByRole('separator', { name: 'Width of the list' })
const widthOf = (): string | undefined => document.getElementById('the-side')?.style.getPropertyValue('--sidebar-w')

beforeEach(() => {
  window.localStorage.clear()
  window.innerWidth = 2000
})

describe('a sidebar', () => {
  it('is shown at its initial width by a browser that kept nothing, with an edge that says its width and range', () => {
    render(<Harness />)
    expect(screen.getByText('What the sidebar holds')).toBeVisible()
    expect(widthOf()).toBe('296px')
    expect(edge()).toHaveAttribute('aria-valuenow', '296')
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
    expect(edge()).toHaveAttribute('aria-valuenow', '328')
    expect(widthOf()).toBe('328px')
    expect(kept()).toEqual({ hidden: false, width: 328 })
    await user.keyboard('{ArrowLeft}')
    expect(kept()).toEqual({ hidden: false, width: 312 })
    await user.keyboard('{End}')
    expect(kept()).toEqual({ hidden: false, width: 420 })
    await user.keyboard('{Home}')
    expect(kept()).toEqual({ hidden: false, width: 180 })
  })

  it('is made wider by dragging its edge, by as far as it is dragged, and stops when it is let go', () => {
    render(<Harness />)
    fireEvent.pointerDown(edge(), { button: 0, clientX: 296, pointerId: 1 })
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
    fireEvent.pointerDown(edge(), { button: 2, clientX: 296, pointerId: 1 })
    fireEvent.pointerMove(edge(), { clientX: 300, pointerId: 1 })
    expect(widthOf()).toBe('296px')
  })

  it.each([SIDEBARS.inbox, SIDEBARS.units])('has no button, and stays whatever its edge is given: $name', async (spec) => {
    const user = userEvent.setup()
    render(<Harness spec={spec} />)
    const its = screen.getByRole('separator')
    expect(screen.queryByRole('button')).toBeNull()
    expect(its).toHaveAttribute('title', 'Drag, or use the arrow keys, to change the width.')
    its.focus()
    await user.keyboard('{Enter}')
    await user.dblClick(its)
    fireEvent.pointerDown(its, { button: 0, clientX: spec.initial, pointerId: 1 })
    fireEvent.pointerMove(its, { clientX: 0, pointerId: 1 })
    fireEvent.pointerUp(its, { clientX: 0, pointerId: 1 })
    expect(screen.getByText('What the sidebar holds')).toBeVisible()
    expect(kept(spec)).toEqual({ hidden: false, width: spec.min })
  })

  it.each([SIDEBARS.inbox, SIDEBARS.units])('that a browser kept hidden is shown again, as wide as it was kept: $name', async (spec) => {
    const user = userEvent.setup()
    keep(spec, { hidden: true, width: 333 })
    render(<Harness spec={spec} />)
    expect(screen.getByText('What the sidebar holds')).toBeVisible()
    expect(widthOf()).toBe('333px')
    screen.getByRole('separator').focus()
    await user.keyboard('{ArrowRight}')
    expect(kept(spec)).toEqual({ hidden: false, width: 349 })
  })

  it('that can be hidden starts so, and hides with Enter on its edge, with nothing in its place and its width kept', async () => {
    const user = userEvent.setup()
    const first = render(<Harness spec={HIDEABLE} />)
    expect(screen.queryByText('What the sidebar holds')).toBeNull()
    first.unmount()
    keep(HIDEABLE, { hidden: false, width: 400 })
    render(<Harness spec={HIDEABLE} />)
    const its = screen.getByRole('separator', { name: 'Width of the comments' })
    expect(its).toHaveAttribute('title', 'Drag, or use the arrow keys, to change the width. Enter hides it.')
    its.focus()
    await user.keyboard('{Enter}')
    expect(document.getElementById('the-side')).toBeNull()
    expect(screen.queryByRole('separator')).toBeNull()
    expect(screen.queryByRole('button')).toBeNull()
    expect(kept(HIDEABLE)).toEqual({ hidden: true, width: 400 })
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
    expect(widthOf()).toBe('296px')
    expect(screen.getByText('What the sidebar holds')).toBeVisible()
  })

  it('still resizes and hides in a browser that keeps nothing, until the page is closed', async () => {
    const user = userEvent.setup()
    const refuse = vi.spyOn(Storage.prototype, 'setItem').mockImplementation(() => {
      throw new Error('refused')
    })
    const read = vi.spyOn(Storage.prototype, 'getItem').mockImplementation(() => {
      throw new Error('refused')
    })
    try {
      const list = render(<Harness />)
      edge().focus()
      await user.keyboard('{ArrowRight}')
      expect(widthOf()).toBe('312px')
      list.unmount()
      render(<ShownThenHidden />)
      await user.click(screen.getByRole('button', { name: 'Show' }))
      screen.getByRole('separator').focus()
      await user.keyboard('{Enter}')
      expect(screen.queryByText('What the sidebar holds')).toBeNull()
    } finally {
      refuse.mockRestore()
      read.mockRestore()
    }
  })
})
