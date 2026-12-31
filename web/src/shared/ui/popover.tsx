import * as React from "react"
import { cn } from "cn"
import { popoverLook } from "./popover-look"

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
        popoverLook,
        className
      )}
      {...props}
    />
  )
}

export { Popover }
