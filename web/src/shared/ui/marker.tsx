import * as React from "react"
import { cn } from "./plain-cn"

/** A line between the messages that is none of them, such as the day and the time after a pause. */
function Marker({ className, ...props }: React.ComponentProps<"div">) {
  return (
    <div
      data-slot="marker"
      className={cn(
        "flex min-h-4 w-full items-center justify-center gap-2 text-xs text-muted-foreground",
        className
      )}
      {...props}
    />
  )
}

function MarkerContent({ className, ...props }: React.ComponentProps<"span">) {
  return (
    <span
      data-slot="marker-content"
      className={cn("min-w-0 wrap-anywhere", className)}
      {...props}
    />
  )
}

export { Marker, MarkerContent }
