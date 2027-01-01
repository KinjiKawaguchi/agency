import type { ReactNode } from 'react'

/** A drawing in the manner of the set of icons, for what the set has no icon of. */
const Mark = ({ children }: { children: ReactNode }) => (
  <svg className="icon" viewBox="0 0 24 24" aria-hidden="true" fill="none" stroke="currentColor" strokeWidth="1.5" strokeLinecap="round" strokeLinejoin="round">{children}</svg>
)

/** A plan that is paid for. */
export const PlanMark = () => <Mark><rect x="3.5" y="6" width="17" height="12.5" rx="2.5" /><path d="M3.5 10.3h17M7 15h3.5" /></Mark>

/** Work that is over. */
export const DoneMark = () => <Mark><circle cx="12" cy="12" r="8.5" /><path d="m8.3 12.3 2.5 2.5 5-5.3" /></Mark>

/** What someone may do. */
export const RightsMark = () => <Mark><path d="m12 3.5 7 2.6v5.4c0 4.4-2.9 7.4-7 9-4.1-1.6-7-4.6-7-9V6.1z" /><path d="m8.8 12 2.3 2.3 4.2-4.5" /></Mark>

/** What someone may see. */
export const SightMark = () => <Mark><path d="M3 12c2-3.9 5.2-6 9-6s7 2.1 9 6c-2 3.9-5.2 6-9 6s-7-2.1-9-6z" /><circle cx="12" cy="12" r="2.7" /></Mark>
