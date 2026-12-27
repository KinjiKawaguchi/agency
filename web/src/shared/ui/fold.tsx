import type { ReactNode } from 'react'

/** What opens and folds in its place. Folded, it is still drawn, so that it can fold away, and nobody can reach it. */
export function Fold({ isOpen, children }: { isOpen: boolean; children: ReactNode }) {
  return (
    <div
      data-open={isOpen || undefined}
      inert={!isOpen}
      aria-hidden={!isOpen || undefined}
      className="grid grid-rows-[0fr] opacity-0 transition-[grid-template-rows,opacity] duration-(--time-change) ease-(--ease-move) motion-reduce:transition-none data-open:grid-rows-[1fr] data-open:opacity-100"
    >
      {/* What folds also cuts: room for the focus outline of what stands at the edge. */}
      <div className="-mx-1 min-h-0 overflow-hidden px-1">{children}</div>
    </div>
  )
}
