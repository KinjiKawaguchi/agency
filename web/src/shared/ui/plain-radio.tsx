import * as React from "react"
import { cn } from "./plain-cn"

/**
 * The radio (radio-group.tsx) for a screen that must stay light: the browser's own, with the same dot, and with neither Base UI nor the cn package. Its edge is the grey
 * of the words beside it, so that one that is not chosen is seen in the dark too. Those of one name are one choice. A class given here says where it stands, and does not replace one of
 * the look's own.
 */
function PlainRadio({ className, ...props }: Omit<React.ComponentProps<"input">, "type">) {
  return (
    <input
      type="radio"
      data-slot="radio"
      className={cn(
        "m-0 size-4 shrink-0 appearance-none rounded-full border border-muted-foreground transition-colors checked:border-primary checked:bg-[radial-gradient(circle,var(--primary)_3.75px,transparent_4.25px)] disabled:cursor-not-allowed disabled:opacity-50",
        className
      )}
      {...props}
    />
  )
}

export { PlainRadio }
