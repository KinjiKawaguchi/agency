import * as React from "react"
import { badgeBase, badgeOutline, badgeSecondary } from "./badge-look"
import { cn } from "./plain-cn"

const LOOKS = { secondary: `${badgeSecondary} border-transparent`, outline: badgeOutline }

/**
 * The badge (badge.tsx) for a screen that must stay light: the same look, with neither Base UI's useRender nor the cn package. A class given here does not replace one of the look's own.
 */
function PlainBadge({
  className,
  variant,
  ...props
}: React.ComponentProps<"span"> & { variant: keyof typeof LOOKS }) {
  return (
    <span
      data-slot="badge"
      data-variant={variant}
      className={cn(badgeBase, LOOKS[variant], className)}
      {...props}
    />
  )
}

export { PlainBadge }
