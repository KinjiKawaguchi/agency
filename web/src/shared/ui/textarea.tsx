import * as React from "react"
import { cn } from "./plain-cn"

/**
 * A field of several lines, as tall as what is written in it. It has no edge and no ground: the box it stands in has both, with the buttons beside it. A class given here says where it stands,
 * and does not replace one of its own.
 */
function Textarea({ className, ...props }: React.ComponentProps<"textarea">) {
  return (
    <textarea
      data-slot="textarea"
      className={cn("field-sizing-content w-full min-w-0 resize-none", className)}
      {...props}
    />
  )
}

export { Textarea }
