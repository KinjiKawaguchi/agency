import * as React from "react"
import { cn } from "./plain-cn"

const LOOKS = {
  /** The outlined button of button.tsx, small. */
  outline: "h-8 justify-center gap-1 border border-input bg-background px-3 text-sm font-semibold whitespace-nowrap hover:bg-muted",
  /** A row of a list, over its whole width; the one that is open has a mark of its own behind it. */
  row: "min-h-9 w-full gap-2 px-3 py-1 text-left text-(length:--text-support) md:not-aria-[current]:hover:bg-muted/60 pointer-coarse:min-h-11 max-md:min-h-11 max-md:px-0 max-md:text-sm",
  /** The heading of a page, which opens something. */
  heading: "min-h-11 gap-2 px-2 text-left text-(length:--text-heading) font-bold hover:bg-muted aria-expanded:bg-muted",
  /** The way back over a page: an icon and a word. */
  back: "min-h-11 gap-1 pr-3 text-sm font-semibold",
}

/**
 * The button (button.tsx) for what must stay light, such as the rows that come with the main menu: neither Base UI nor the cn package. Its looks are those a page needs before
 * anything else is loaded. A class given here says where it stands, and does not replace one of the look's own.
 */
function PlainButton({ className, look, ...props }: React.ComponentProps<"button"> & { look: keyof typeof LOOKS }) {
  return (
    <button
      type="button"
      data-slot="button"
      className={cn("inline-flex items-center rounded-md text-foreground transition-colors", LOOKS[look], className)}
      {...props}
    />
  )
}

export { PlainButton }
