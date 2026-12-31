// The marks of the timeline: what a step's state looks like, and the fold of a row.
import type { ReactNode } from 'react'
import { Icon } from '@/icons/Icon'
import type { RunKind, ShownKind } from '../model/shownPlan'

const ring = (props: { opacity?: number } = {}): ReactNode => <circle cx="9" cy="9" r="7.5" fill="none" stroke="currentColor" strokeWidth="1.5" {...props} />

const underWay: ReactNode = (
  <>
    {ring({ opacity: 0.25 })}
    <path className="tl-spin" d="M9 1.5A7.5 7.5 0 0 1 16.5 9" fill="none" stroke="currentColor" strokeWidth="2.2" strokeLinecap="round" />
    <circle className="tl-core" cx="9" cy="9" r="3" fill="currentColor" />
  </>
)

/** A ring with what says the state inside, which comes in as the state is reached. */
const reached = (inside: ReactNode): ReactNode => (
  <g className="tl-pop">
    {ring()}
    {inside}
  </g>
)

const MARKS: Readonly<Record<ShownKind, ReactNode>> = {
  todo: ring(),
  doing: underWay,
  waiting: reached(<path d="M9 5v4.2l2.8 1.7" fill="none" stroke="currentColor" strokeWidth="1.8" />),
  blocked: reached(<path d="M5 9h8" stroke="currentColor" strokeWidth="2.5" />),
  unchanged: underWay,
  paused: reached(<path d="M7 6v6M11 6v6" stroke="currentColor" strokeWidth="1.8" />),
  done: reached(<path className="tl-tick" d="M5.3 9.2l2.6 2.6 4.8-5.2" fill="none" stroke="currentColor" strokeWidth="2" />),
  dropped: ring(),
}

const RUN_MARKS: Readonly<Record<RunKind, ReactNode>> = {
  doing: underWay,
  ended: reached(<rect x="6" y="6" width="6" height="6" rx="1" fill="currentColor" />),
  failed: reached(<path d="M6 6l6 6M12 6l-6 6" stroke="currentColor" strokeWidth="2" />),
  stopped: reached(<path d="M4 14L14 4" stroke="currentColor" strokeWidth="1.5" />),
}

/** A mark, drawn anew when the state changes, so that the new one comes in. */
function Mark({ kind, label, children }: { kind: string; label: string; children: ReactNode }) {
  return (
    <span className="tl-mark" role="img" aria-label={label}>
      <svg key={kind} viewBox="0 0 18 18" aria-hidden="true">
        {children}
      </svg>
    </span>
  )
}

export const StepMark = ({ kind, label }: { kind: ShownKind; label: string }) => <Mark kind={kind} label={label}>{MARKS[kind]}</Mark>

/** The mark of a background run. Of one that is over it is never that of a done step. */
export const RunMark = ({ kind, label }: { kind: RunKind; label: string }) => <Mark kind={kind} label={label}>{RUN_MARKS[kind]}</Mark>

export function Chevron() {
  return (
    <span className="tl-chevron">
      <Icon name="open" />
    </span>
  )
}

export function WarningMark() {
  return (
    <svg viewBox="0 0 18 18" aria-hidden="true">
      <path d="M9 2l7.5 13.5h-15z" fill="none" stroke="currentColor" strokeWidth="1.5" />
      <path d="M9 7v4M9 13v.1" stroke="currentColor" strokeWidth="1.8" />
    </svg>
  )
}
