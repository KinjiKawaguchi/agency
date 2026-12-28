// The classes of the badge (badge.tsx) that the light one (plain-badge.tsx) draws too, so that both have one look. The base leaves the colour of the border open: the light one joins classes as they are, and two that set it would leave it to chance.

export const badgeBase =
  "group/badge inline-flex h-5 w-fit shrink-0 items-center justify-center gap-1 overflow-hidden rounded-4xl border px-2 py-0.5 text-xs font-medium whitespace-nowrap has-data-[icon=inline-end]:pr-1.5 has-data-[icon=inline-start]:pl-1.5 aria-invalid:border-destructive aria-invalid:ring-destructive/20 dark:aria-invalid:ring-destructive/40 [&>svg]:pointer-events-none [&>svg]:size-3!"

export const badgeSecondary = "bg-muted text-muted-foreground"

export const badgeOutline =
  "border-border text-foreground [a]:hover:bg-muted [a]:hover:text-muted-foreground"
