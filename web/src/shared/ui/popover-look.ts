// The classes of the popover (popover.tsx) that the light one (plain-popover.tsx) draws too, so that both have one look.

export const popoverLook =
  "m-0 w-80 max-w-[calc(100vw-16px)] scale-95 rounded-xl bg-(--bg) p-2 text-sm text-foreground opacity-0 shadow-(--shadow-float) ring-1 ring-border transition-[scale,opacity,display,overlay] transition-discrete duration-(--time-change) ease-(--ease-move) motion-reduce:transition-none open:scale-100 open:opacity-100 starting:open:scale-95 starting:open:opacity-0"
