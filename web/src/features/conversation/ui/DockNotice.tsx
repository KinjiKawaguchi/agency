import type { AriaRole, ReactNode } from 'react'
import { useI18n } from '@/i18n'
import { Info } from '@/shared/ui/info'
import './dock.css'
import '@/i18n/areas/talk'

interface Props {
  /** What it is, in a few words. */
  what: string
  /** The whole of it, behind the ⓘ at the end of the words. */
  why: string
  /** Something does not work, and writing or reading stops at it. It is red; any other notice only tells. */
  isTrouble?: boolean
  role?: AriaRole
  className: string
  /** The way on. */
  children?: ReactNode
}

/** One line over the box to write: what there is to know before writing, with one mark for the rest of it. */
export function DockNotice({ what, why, isTrouble = false, role, className, children }: Props) {
  const { t } = useI18n()
  return (
    <div className={`talk-notice ${isTrouble ? 'is-trouble ' : ''}${className}`} role={role}>
      <span className="talk-notice-line">
        <strong>{what}</strong>{' '}
        <Info label={t.talk.more(what)} isTrouble={isTrouble}>
          {why}
        </Info>
      </span>{' '}
      {children}
    </div>
  )
}
