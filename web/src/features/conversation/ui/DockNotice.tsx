import '@/i18n/areas/chatState'
import type { AriaRole, ReactNode } from 'react'
import { useI18n } from '@/i18n'
import { AlertMark } from '@/shared/ui/alert-mark'
import { PlainButton } from '@/shared/ui/plain-button'
import { LaterInfo } from '@/shared/LaterInfo'
import './dock.css'
import '@/i18n/areas/talk'

interface Props {
  /** What it is, in a few words. */
  what: string
  /** The whole of it, behind the ⓘ and the words. */
  why?: string | undefined
  /** Something does not work, and writing or reading stops at it. It is red; any other notice only tells. */
  isTrouble?: boolean
  role?: AriaRole
  className?: string
  /** The way on. */
  children?: ReactNode
}

/** One line over the box to write: what there is to know before writing, with one mark for the rest of it. */
export function DockNotice({ what, why, isTrouble = false, role, className, children }: Props) {
  const { t } = useI18n()
  const classes = ['talk-notice', isTrouble && 'is-trouble', className].filter(Boolean).join(' ')
  return (
    <div className={classes} role={role ?? (isTrouble ? 'alert' : 'status')}>
      {why === undefined ? (
        <span className="talk-notice-line"><AlertMark /><strong>{what}</strong></span>
      ) : (
        <LaterInfo said={what} label={t.talk.more(what)} isTrouble={isTrouble}>{' '}{why}</LaterInfo>
      )}
      {children}
    </div>
  )
}

export function SignIn() {
  const { t } = useI18n()
  return <PlainButton look="outline" onClick={() => window.location.reload()}>{t.chatState.signIn}</PlainButton>
}
