import * as React from "react"
import { inputLook } from "./input-look"
import { cn } from "./plain-cn"

/**
 * The input (input.tsx) for a screen that must stay light: the same look, with neither Base UI nor the cn package. A class given here says where it stands, and does not replace one of the
 * look's own.
 */
function PlainInput({ className, ...props }: React.ComponentProps<"input">) {
  return (
    <input data-slot="input" className={cn(inputLook, className)} {...props} />
  )
}

export { PlainInput }
