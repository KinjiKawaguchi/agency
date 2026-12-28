import { act, render } from '@testing-library/react'
import { useState } from 'react'
import { Sidebar, SidebarMenu, SidebarMenuButton, SidebarMenuItem, SidebarProvider } from './sidebar'
import { SidebarMenuSub, SidebarMenuSubButton, SidebarMenuSubItem } from './sidebar-sub'

// The browser's frames come when the test says so, and each entry stands 40 px below the one before it.
let frames: Map<number, () => void>
let asked: number
// How far the whole menu's entries stand from its top, and where the mark was each time the browser was asked for its place.
let shift: number
let stood: string[]
let last: number
// The theme's classes are not read here, and a list without them counts as a row: the side menu's direction is said by itself.
let direction: HTMLStyleElement

const frame = (): void =>
  act(() => {
    const due = [...frames.values()]
    frames.clear()
    for (const work of due) work()
  })

beforeEach(() => {
  frames = new Map()
  asked = 0
  shift = 0
  stood = []
  last = 0
  direction = document.createElement('style')
  direction.textContent = '[data-slot=sidebar-menu] { flex-direction: column; }'
  document.head.append(direction)
  vi.stubGlobal('requestAnimationFrame', (work: () => void) => {
    last += 1
    frames.set(last, work)
    return last
  })
  vi.stubGlobal('cancelAnimationFrame', (id: number) => frames.delete(id))
  vi.spyOn(Element.prototype, 'getBoundingClientRect').mockImplementation(function (this: Element) {
    asked += 1
    if (this.matches('[data-slot=sidebar-menu-mark]')) stood.push((this as HTMLElement).style.top)
    const at = [...document.querySelectorAll('[data-slot=sidebar-menu-button], [data-slot=sidebar-menu-sub-button]')].indexOf(this)
    return at < 0 ? new DOMRect(10, 100, 200, 400) : new DOMRect(18, 100 + shift + 40 * at, 184, 32)
  })
})
afterEach(() => {
  direction.remove()
  vi.unstubAllGlobals()
  vi.restoreAllMocks()
})

function Menu({ open, isFolded = false }: { open: string | undefined; isFolded?: boolean }) {
  return (
    <SidebarProvider open={!isFolded} onOpenChange={() => undefined}>
      <Sidebar>
        <SidebarMenu>
          {['one', 'two', 'three'].map((name) => (
            <SidebarMenuItem key={name}>
              <SidebarMenuButton isActive={name === open}>{name}</SidebarMenuButton>
            </SidebarMenuItem>
          ))}
        </SidebarMenu>
      </Sidebar>
    </SidebarProvider>
  )
}

const mark = (): HTMLElement | null => document.querySelector('[data-slot=sidebar-menu-mark]')

describe('the mark behind the open entry', () => {
  it('stands at the entry once the next frame begins, and asks the browser for no place before it', () => {
    const { rerender } = render(<Menu open="two" />)
    rerender(<Menu open="two" />)
    expect(asked).toBe(0)
    expect(frames.size).toBe(1)
    frame()
    expect(mark()?.style).toMatchObject({ top: '40px', left: '8px', right: '8px' })
    expect(mark()?.style.getPropertyValue('--mark-height')).toBe('32px')
    expect(mark()).not.toHaveAttribute('data-slides')
  })

  it('slides to another entry that is opened, and goes when none is open', () => {
    const { rerender } = render(<Menu open="one" />)
    frame()
    rerender(<Menu open="three" />)
    frame()
    expect(mark()).toHaveStyle({ top: '80px' })
    expect(mark()).toHaveAttribute('data-slides', 'true')
    rerender(<Menu open={undefined} />)
    frame()
    expect(mark()).toBeNull()
  })

  it('slides from where the last entry stands now, not from where it stood before the menu changed its shape', () => {
    const { rerender } = render(<Menu open="one" />)
    frame()
    shift = 7
    rerender(<Menu open="three" />)
    frame()
    expect(stood).toEqual(['7px'])
    expect(mark()).toHaveStyle({ top: '87px' })
    expect(mark()).toHaveAttribute('data-slides', 'true')
  })

  it.each([
    ['a bar', '', 'row'],
    ['a side menu', 'row', ''],
  ])('stands at its place at once when the menu turns into %s, and slides there again after that', (_shape, before, after) => {
    const { rerender } = render(<Menu open="one" />)
    const menu = document.querySelector<HTMLElement>('[data-slot=sidebar-menu]')
    if (menu === null) throw new Error('no menu')
    menu.style.flexDirection = before
    frame()
    menu.style.flexDirection = after
    rerender(<Menu open="three" />)
    frame()
    expect(mark()).toHaveStyle({ top: '80px' })
    expect(mark()).not.toHaveAttribute('data-slides')
    rerender(<Menu open="one" />)
    frame()
    expect(mark()).toHaveAttribute('data-slides', 'true')
  })

  it('is read again in the next frame when the menu is folded', () => {
    const { rerender } = render(<Menu open="one" />)
    frame()
    rerender(<Menu open="one" isFolded />)
    expect(frames.size).toBe(1)
  })

  it('goes to a row that comes by itself, without a draw of the menu', async () => {
    let bring = (): void => undefined
    function Rows() {
      const [isThere, setThere] = useState(false)
      bring = () => setThere(true)
      return isThere ? (
        <SidebarMenuSub isRoomHeld>
          <SidebarMenuSubItem>
            <SidebarMenuSubButton isActive>row</SidebarMenuSubButton>
          </SidebarMenuSubItem>
        </SidebarMenuSub>
      ) : null
    }
    render(
      <SidebarProvider open onOpenChange={() => undefined}>
        <SidebarMenu>
          <SidebarMenuItem>
            <SidebarMenuButton isActive>one</SidebarMenuButton>
            <Rows />
          </SidebarMenuItem>
        </SidebarMenu>
      </SidebarProvider>
    )
    // The draw of the mark asks for a frame too: none is left once the menu is still.
    await act(async () => Promise.resolve())
    for (let last = 0; last < 5 && frames.size > 0; last += 1) {
      frame()
      await act(async () => Promise.resolve())
    }
    expect(frames.size).toBe(0)
    expect(mark()).toHaveStyle({ top: '0px' })
    await act(async () => {
      bring()
      await Promise.resolve()
    })
    frame()
    expect(mark()).toHaveStyle({ top: '40px' })
  })

  it('asks for nothing more once the menu is gone', () => {
    const { unmount } = render(<Menu open="one" />)
    unmount()
    expect(frames.size).toBe(0)
  })
})
