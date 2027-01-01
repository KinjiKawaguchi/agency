import type { ReactNode } from 'react'
import { useI18n } from '@/i18n'
import { Part } from '@/shared/Part'
import { Skeleton } from '@/shared/Skeleton'
import { PROGRESS_DAYS } from './progressDays'
import './progress.css'
import '@/i18n/areas/unitState'

/**
 * The room of the buttons for the period, which come with the files of the section: their words in their size, unseen and unheard. Where the line is too narrow for the title and the
 * buttons, the title is broken and the line is higher, so that the room has to be as wide as the buttons are.
 */
function PeriodRoom() {
  const { t } = useI18n()
  return <span className="op-period-room">{PROGRESS_DAYS.map((days) => <span key={days}>{t.unitState.progress.days(days)}</span>)}</span>
}

/** The section of the org's progress under its title, whatever stands in it: the numbers, or that they are on the way, or that they did not come. */
export function ProgressPart({ end = <PeriodRoom />, children }: { end?: ReactNode; children: ReactNode }) {
  const { t } = useI18n()
  return <Part title={t.unitState.progress.title} icon="activity" className="op" end={end}>{children}</Part>
}

/** One figure: its value and what it is of, with a note where it does not say all. */
export function Figure({ label, note, children }: { label: string; note?: string | undefined; children: ReactNode }) {
  return (
    <div className="op-figure">
      <b>{children}</b>
      <span>{label}</span>
      {note === undefined ? null : <span>{note}</span>}
    </div>
  )
}

/** What stands for the numbers until they are here, as high as they begin: while the files of the section come, and while the node is asked. */
export function ProgressWaits() {
  const { t } = useI18n()
  const { figures, teams } = t.unitState.progress
  return (
    <>
      <div className="op-figures" aria-busy="true">
        {[figures.merged, figures.reverts, figures.members, figures.busy, figures.cost].map((label) => <Figure key={label} label={label}><Skeleton kind="short" /></Figure>)}
      </div>
      <div className="op-days"><Skeleton kind="box" /></div>
      <div className="op-teams"><h4>{teams}</h4><Skeleton kind="line" /><Skeleton kind="line" /></div>
    </>
  )
}
