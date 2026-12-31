import * as React from "react"
import { cn } from "./plain-cn"

/** The box of a line that can be chosen with any number of others. The browser draws it in the ink, so it needs no library; the line's words are its label. */
function Checkbox({ className, ...props }: Omit<React.ComponentProps<"input">, "type">) {
  return (
    <input
      type="checkbox"
      data-slot="checkbox"
      className={cn("m-0 size-4 shrink-0 cursor-pointer accent-(--ink) disabled:cursor-not-allowed disabled:opacity-50", className)}
      {...props}
    />
  )
}

export { Checkbox }
