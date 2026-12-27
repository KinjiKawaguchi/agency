import * as React from "react"
import { cn } from "cn"

/**
 * What opens beside the button whose `popoverTarget` is its `id`. The browser opens and closes it, at a press on that button, on Escape and at a press outside, and gives the focus back.
 * The caller says where it stands, with `inset`: it has a fixed place, so it needs no library that works one out.
 */
function Popover({ className, ...props }: React.ComponentProps<"div">) {
  return (
    <div
      popover="auto"
      role="dialog"
      data-slot="popover"
      className={cn(
        "m-0 w-80 max-w-[calc(100vw-16px)] scale-95 rounded-xl bg-(--bg) p-2 text-sm text-foreground opacity-0 shadow-(--shadow-float) ring-1 ring-border transition-[scale,opacity,display,overlay] transition-discrete duration-(--time-change) ease-(--ease-move) motion-reduce:transition-none open:scale-100 open:opacity-100 starting:open:scale-95 starting:open:opacity-0",
        className
      )}
      {...props}
    />
  )
}

export { Popover }
