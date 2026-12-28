import * as React from "react"
import { cn } from "./plain-cn"

const VARIANTS = {
  secondary: "max-w-[80%] *:data-[slot=bubble-content]:bg-(--accent-soft)",
  ghost:
    "max-w-full *:data-[slot=bubble-content]:rounded-none *:data-[slot=bubble-content]:p-0",
}

/** What one message says: `secondary` on a ground of its own, `ghost` as plain text over the whole width. */
function Bubble({
  variant,
  className,
  ...props
}: React.ComponentProps<"div"> & {
  variant: keyof typeof VARIANTS
}) {
  return (
    <div
      data-slot="bubble"
      data-variant={variant}
      className={cn("flex w-fit min-w-0 flex-col", VARIANTS[variant], className)}
      {...props}
    />
  )
}

function BubbleContent({ className, ...props }: React.ComponentProps<"div">) {
  return (
    <div
      data-slot="bubble-content"
      className={cn(
        "w-fit max-w-full min-w-0 overflow-hidden rounded-xl px-3 py-2 text-sm leading-relaxed wrap-anywhere",
        className
      )}
      {...props}
    />
  )
}

export { Bubble, BubbleContent }
