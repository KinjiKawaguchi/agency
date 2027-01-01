import * as React from "react"
import { cn } from "./plain-cn"
import { useSidebar } from "./sidebar"

/** What waits under an entry, on a line that comes down from the entry's icon and branches to each row. It grows into its place when it comes, unless its room was held for it (`isRoomHeld`), and folds away with the sidebar, the little room under the rows too. A phone's bar has no room for it: do not draw it there. */
function SidebarMenuSub({
  className,
  isRoomHeld = false,
  ...props
}: React.ComponentProps<"ul"> & { isRoomHeld?: boolean }) {
  const { state } = useSidebar()

  return (
    <div
      inert={state === "collapsed"}
      className={cn(
        "grid grid-rows-[1fr] transition-[grid-template-rows,opacity] duration-(--time-change) ease-(--ease-move) group-data-[collapsible=icon]:grid-rows-[0fr] group-data-[collapsible=icon]:opacity-0 motion-reduce:transition-none starting:opacity-0",
        isRoomHeld ? undefined : "starting:grid-rows-[0fr]"
      )}
    >
      <ul
        data-slot="sidebar-menu-sub"
        className={cn("ml-5 min-h-0 min-w-0 list-none overflow-hidden pl-2.5 after:block after:h-1.5", className)}
        {...props}
      />
    </div>
  )
}

/** `isAdded`: the row came by a press for more, so it grows into its place. The rows that are there from the start do not move. */
function SidebarMenuSubItem({
  className,
  isAdded = false,
  ...props
}: React.ComponentProps<"li"> & { isAdded?: boolean }) {
  return (
    <li
      data-slot="sidebar-menu-sub-item"
      className={cn(
        "relative h-7 min-w-0 pointer-coarse:h-11 before:absolute before:top-0 before:-left-2.5 before:h-1/2 before:w-2 before:rounded-bl-md before:border-b before:border-l before:border-input not-last:after:absolute not-last:after:inset-y-0 not-last:after:-left-2.5 not-last:after:border-l not-last:after:border-input",
        isAdded ? "transition-[height,opacity] duration-(--time-change) ease-(--ease-move) motion-reduce:transition-none starting:h-0 starting:opacity-0" : undefined,
        className
      )}
      {...props}
    />
  )
}

/** A row under an entry: its words stand under the entry's word. Give `render` a link for a row that goes to a page. */
function SidebarMenuSubButton({
  render = <button type="button" />,
  isActive = false,
  className,
  ...props
}: React.ComponentProps<"button"> & {
  render?: React.ReactElement<Record<string, unknown>>
  isActive?: boolean
}) {
  return React.cloneElement(render, {
    "data-slot": "sidebar-menu-sub-button",
    "data-active": isActive ? "" : undefined,
    ...props,
    className: cn(
      "flex h-full w-full items-center gap-2 overflow-hidden rounded-md px-2.5 text-left text-(length:--text-support) whitespace-nowrap text-muted-foreground transition-colors hover:bg-muted/60 hover:text-foreground data-active:text-foreground data-active:hover:bg-transparent",
      className
    ),
  })
}

export { SidebarMenuSub, SidebarMenuSubButton, SidebarMenuSubItem }
