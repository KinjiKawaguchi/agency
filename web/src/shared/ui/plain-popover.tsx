import * as React from "react"
import { cn } from "./plain-cn"
import { popoverLook } from "./popover-look"

/**
 * The popover (popover.tsx) for a screen that must stay light: the same element and look, without the cn package. A class given here does not replace one of the look's own.
 */
function PlainPopover({ className, ...props }: React.ComponentProps<"div">) {
  return <div popover="auto" role="dialog" data-slot="popover" className={cn(popoverLook, className)} {...props} />
}

export { PlainPopover }
