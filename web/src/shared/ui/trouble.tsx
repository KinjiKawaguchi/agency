import type * as React from "react"

import { cn } from "./plain-cn"
import { Info } from "./info"
import { PlainButton } from "./plain-button"

/**
 * One line for what went wrong: the mark and what happened, which are one button that says why, and at the line's end what can be done. Why, and what follows from it, never stands on
 * the line.
 */
function Trouble({
  what,
  label,
  act,
  className,
  children,
}: {
  what: string
  /** What the card behind the line is called. */
  label: string
  act: { word: string; press: () => void }
  className?: string
  children: React.ReactNode
}) {
  return (
    <div role="status" data-slot="trouble" className={cn("flex flex-wrap items-center gap-x-1.5 gap-y-1 text-(length:--text-support) leading-normal", className)}>
      <Info label={label} said={what} isTrouble>
        {children}
      </Info>
      <PlainButton look="outline" className="ml-auto" onClick={act.press}>
        {act.word}
      </PlainButton>
    </div>
  )
}

export { Trouble }
