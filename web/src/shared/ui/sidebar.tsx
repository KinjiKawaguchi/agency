import * as React from "react"
import { flushSync } from "react-dom"
import { cn } from "./plain-cn"

type SidebarContextProps = {
  state: "expanded" | "collapsed"
  toggleSidebar: () => void
}

const SidebarContext = React.createContext<SidebarContextProps | null>(null)

function useSidebar() {
  const context = React.useContext(SidebarContext)
  if (!context) {
    throw new Error("useSidebar must be used within a SidebarProvider.")
  }

  return context
}

/** Holds whether the sidebar is open to its words or folded to its icons. The caller keeps it. */
function SidebarProvider({
  open,
  onOpenChange,
  className,
  ...props
}: React.ComponentProps<"div"> & {
  open: boolean
  onOpenChange: (open: boolean) => void
}) {
  const contextValue = React.useMemo<SidebarContextProps>(
    () => ({
      state: open ? "expanded" : "collapsed",
      toggleSidebar: () => onOpenChange(!open),
    }),
    [open, onOpenChange]
  )

  return (
    <SidebarContext.Provider value={contextValue}>
      <div
        data-slot="sidebar-wrapper"
        className={cn("min-h-dvh w-full md:flex", className)}
        {...props}
      />
    </SidebarContext.Provider>
  )
}

/** A rail at the side; on a phone, a bar at the foot of the screen, which is never folded. An icon stands at the same place whether the rail is open or folded. */
function Sidebar({ className, ...props }: React.ComponentProps<"div">) {
  const { state } = useSidebar()

  return (
    <div
      data-slot="sidebar"
      data-state={state}
      data-collapsible={state === "collapsed" ? "icon" : ""}
      className={cn(
        "group z-(--layer-menu) flex bg-(--bg) text-foreground max-md:fixed max-md:inset-x-0 max-md:bottom-0 max-md:border-t max-md:h-(--tabbar-h) max-md:border-border max-md:pr-[env(safe-area-inset-right,0px)] max-md:pl-[env(safe-area-inset-left,0px)]",
        "md:sticky md:top-0 md:h-dvh md:w-[calc(240px+env(safe-area-inset-left,0px))] md:shrink-0 md:flex-col md:border-r md:border-border md:py-2 md:transition-[width] md:duration-(--time-change) md:ease-(--ease-move) md:pl-[env(safe-area-inset-left,0px)] md:data-[collapsible=icon]:w-[calc(56px+env(safe-area-inset-left,0px))] motion-reduce:transition-none",
        className
      )}
      {...props}
    />
  )
}

/** What stands above the entries, in one row: the button that folds the sidebar, and a word that goes when it is folded. A phone's bar has none. */
function SidebarHeader({ className, ...props }: React.ComponentProps<"div">) {
  return (
    <div
      data-slot="sidebar-header"
      className={cn("flex items-center px-2 max-md:hidden", className)}
      {...props}
    />
  )
}

function SidebarContent({ className, ...props }: React.ComponentProps<"div">) {
  return (
    <div
      data-slot="sidebar-content"
      className={cn(
        "flex min-h-0 flex-1 flex-col gap-2 md:overflow-x-clip md:overflow-y-auto md:px-2 md:pt-1",
        className
      )}
      {...props}
    />
  )
}

function SidebarFooter({ className, ...props }: React.ComponentProps<"div">) {
  return (
    <div
      data-slot="sidebar-footer"
      className={cn("flex flex-col gap-0.5 px-2 max-md:hidden", className)}
      {...props}
    />
  )
}

interface Place {
  top: number
  height: number
  /** How far the entry's ends are from the menu's, so that the mark keeps to them while the menu folds. */
  left: number
  right: number
  /** Another entry was opened, so the mark slides there; when the entry itself moves, or the menu turns from a side menu into a bar or back, the mark stands at its place at once. */
  slides: boolean
}

/** Where a row stands in the menu. */
function placeOf(menu: HTMLElement, row: HTMLElement): Omit<Place, "slides"> {
  const from = menu.getBoundingClientRect()
  const at = row.getBoundingClientRect()
  return { top: at.top - from.top, height: at.height, left: at.left - from.left, right: from.right - at.right }
}

/** The place that is kept where the mark stands there already, so that nothing is drawn again. */
const movedTo = (next: Place) => (now: Place | undefined) =>
  now?.top === next.top && now.height === next.height && now.left === next.left && now.right === next.right ? now : next

/**
 * Where the open row stands in the menu: the innermost one that is shown, so an entry when the sidebar is folded. It is read again whenever the menu was drawn, gets another row or changes its size.
 * After a draw it is read in the next frame, before that frame is painted: read at once, each of the draws of a page that loads would make the browser lay the whole page out.
 */
function useMark(state: string) {
  const menu = React.useRef<HTMLUListElement>(null)
  const marked = React.useRef<HTMLElement>(undefined)
  const wasBar = React.useRef(false)
  const [place, setPlace] = React.useState<Place>()
  const read = React.useCallback(() => {
    // A phone's bar has entries only, whatever rows are about to leave it.
    const isBar = menu.current !== null && getComputedStyle(menu.current).flexDirection === "row"
    const inner = state === "collapsed" || isBar ? null : menu.current?.querySelector<HTMLElement>("[data-slot=sidebar-menu-sub-button][data-active]")
    const open = inner ?? menu.current?.querySelector<HTMLElement>("[data-slot=sidebar-menu-button][data-active]")
    if (!menu.current || !open) {
      marked.current = undefined
      return setPlace(undefined)
    }
    const last = marked.current
    const next = { ...placeOf(menu.current, open), slides: last !== undefined && last !== open && isBar === wasBar.current }
    wasBar.current = isBar
    if (next.slides && last?.isConnected) {
      // The mark slides from where the last row stands now, not from where it stood before the menu changed its shape. The browser takes the place for the start of the slide once it is asked for it.
      const start = { ...placeOf(menu.current, last), slides: false }
      flushSync(() => setPlace(movedTo(start)))
      menu.current.querySelector("[data-slot=sidebar-menu-mark]")?.getBoundingClientRect()
    }
    marked.current = open
    setPlace(movedTo(next))
  }, [state])
  React.useLayoutEffect(() => {
    const frame = requestAnimationFrame(() => flushSync(read))
    return () => cancelAnimationFrame(frame)
  })
  React.useLayoutEffect(() => {
    const observer = typeof ResizeObserver === "undefined" ? undefined : new ResizeObserver(() => flushSync(read))
    if (menu.current) observer?.observe(menu.current)
    // Rows under an entry come by themselves, and where their room was held the menu keeps its size.
    const rows = new MutationObserver(() => requestAnimationFrame(() => flushSync(read)))
    if (menu.current) rows.observe(menu.current, { subtree: true, childList: true, attributeFilter: ["data-active"] })
    return () => {
      observer?.disconnect()
      rows.disconnect()
    }
  }, [read])
  return { menu, place }
}

/** The entries. A mark slides to the one that is open. */
function SidebarMenu({
  className,
  children,
  ...props
}: React.ComponentProps<"ul">) {
  const { state } = useSidebar()
  const { menu, place } = useMark(state)

  return (
    <ul
      ref={menu}
      data-slot="sidebar-menu"
      className={cn(
        "relative isolate flex w-full min-w-0 list-none md:flex-col md:gap-0.5",
        className
      )}
      {...props}
    >
      {place !== undefined && (
        <li
          aria-hidden="true"
          data-slot="sidebar-menu-mark"
          data-slides={place.slides || undefined}
          style={{ top: place.top, left: place.left, right: place.right, "--mark-height": `${place.height}px` } as React.CSSProperties}
          className="absolute -z-10 transition-[top,left,right,height] duration-(--time-change) ease-(--ease-move) not-data-slides:transition-none motion-reduce:transition-none max-md:h-0.5 max-md:bg-foreground md:h-(--mark-height) md:rounded-md md:bg-(--accent-soft)"
        />
      )}
      {children}
    </ul>
  )
}

function SidebarMenuItem({ className, ...props }: React.ComponentProps<"li">) {
  return (
    <li
      data-slot="sidebar-menu-item"
      className={cn("relative min-w-0 max-md:flex-1", className)}
      {...props}
    />
  )
}

const entry = cn(
  "flex h-8 items-center gap-[11px] overflow-hidden rounded-md px-[11px] text-left text-(length:--text-support) font-medium whitespace-nowrap text-muted-foreground transition-colors hover:text-foreground md:hover:bg-muted/60 data-active:text-foreground md:data-active:hover:bg-transparent [&_svg]:shrink-0",
  "md:pointer-coarse:h-11 md:[&_svg]:size-4.5 max-md:h-14 max-md:flex-col max-md:justify-center max-md:gap-0.5 max-md:rounded-none max-md:px-0.5 max-md:text-(length:--text-note)"
)

/** An entry. It is low for a pointer, and as high as a finger needs on a touch screen. Give `render` a link for an entry that goes to a page. */
function SidebarMenuButton({
  render = <button type="button" />,
  isActive = false,
  className,
  ...props
}: React.ComponentProps<"button"> & {
  render?: React.ReactElement<Record<string, unknown>>
  isActive?: boolean
}) {
  return React.cloneElement(render, {
    "data-slot": "sidebar-menu-button",
    "data-active": isActive ? "" : undefined,
    ...props,
    className: cn(entry, "w-full", className),
  })
}

/** Folds the sidebar and opens it again. It is as wide as the folded sidebar's icons, so that it stands under the pointer in both. Give it an icon and a name. */
function SidebarTrigger({
  className,
  ...props
}: Omit<React.ComponentProps<"button">, "onClick">) {
  const { state, toggleSidebar } = useSidebar()

  return (
    <button
      type="button"
      data-slot="sidebar-trigger"
      aria-expanded={state === "expanded"}
      onClick={toggleSidebar}
      className={cn(entry, "w-10 shrink-0", className)}
      {...props}
    />
  )
}

/** The word of an entry: it fades when the sidebar is folded, and stays the entry's name for a screen reader. */
function SidebarMenuWord({ className, ...props }: React.ComponentProps<"span">) {
  return (
    <span
      data-slot="sidebar-menu-word"
      className={cn(
        "min-w-0 truncate transition-opacity duration-(--time-change) md:group-data-[collapsible=icon]:opacity-0",
        className
      )}
      {...props}
    />
  )
}

/** A count at the end of an entry. It rides on the entry's edge, so that it ends up at the icon's corner when the sidebar is folded. */
function SidebarMenuBadge({
  className,
  ...props
}: React.ComponentProps<"div">) {
  return (
    <div
      data-slot="sidebar-menu-badge"
      className={cn(
        "pointer-events-none absolute flex h-4.5 min-w-4.5 items-center justify-center rounded-md bg-(--seal) px-1.25 text-(length:--text-note) font-semibold text-(--on-seal) tabular-nums select-none",
        "max-md:top-1 max-md:left-[calc(50%+4px)] md:top-[7px] md:right-2 md:pointer-coarse:top-[13px] md:transition-[top,right] md:duration-(--time-change) md:ease-(--ease-move) md:group-data-[collapsible=icon]:-top-0.5 md:group-data-[collapsible=icon]:-right-1 motion-reduce:transition-none",
        className
      )}
      {...props}
    />
  )
}

/** The room of the rows under an entry (sidebar-sub.tsx) while they are read, so that they move nothing when they come. The folded sidebar shows no rows and holds none. `isUnderRows`: it goes on under rows that are there, which have the little room at the end already. */
function SidebarMenuSubRoom({ lines, isUnderRows = false }: { lines: number; isUnderRows?: boolean }) {
  return (
    <div
      aria-hidden="true"
      data-slot="sidebar-menu-sub-room"
      className={cn("group-data-[collapsible=icon]:hidden", isUnderRows ? undefined : "pb-1.5")}
    >
      {Array.from({ length: lines }, (_, at) => (
        <div key={at} className="h-7 pointer-coarse:h-11" />
      ))}
    </div>
  )
}

export {
  Sidebar,
  SidebarContent,
  SidebarFooter,
  SidebarHeader,
  SidebarMenu,
  SidebarMenuBadge,
  SidebarMenuButton,
  SidebarMenuItem,
  SidebarMenuSubRoom,
  SidebarMenuWord,
  SidebarProvider,
  SidebarTrigger,
  useSidebar,
}
