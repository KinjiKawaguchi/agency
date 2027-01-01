/** How many of a number are done, as a ring that fills and the two numbers beside it. The label is what it says read aloud. */
export function ProgressRing({ done, total, label }: { done: number; total: number; label: string }) {
  return (
    <span role="img" aria-label={label} className="flex flex-none items-center gap-1 text-(length:--text-support) font-normal text-(--ink-3) tabular-nums">
      <svg viewBox="0 0 16 16" fill="none" stroke="currentColor" strokeWidth="2.5" aria-hidden="true" className="size-4">
        <circle cx="8" cy="8" r="6" opacity="0.25" />
        {done === 0 ? null : <circle className="stroke-(--ok)" cx="8" cy="8" r="6" pathLength="100" strokeDasharray={`${(done / total) * 100} 100`} transform="rotate(-90 8 8)" />}
      </svg>
      <span aria-hidden="true">{`${done}/${total}`}</span>
    </span>
  )
}
