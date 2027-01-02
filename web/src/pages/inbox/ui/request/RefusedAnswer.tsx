import '@/i18n/areas/requestParts'
import type { ReactNode } from 'react'
import { useI18n } from '@/i18n'
import type { AnswerRecovery } from '@/entities/outbox'
import { FramedNotice } from '@/shared/ui/framed-notice'
import { PlainButton } from '@/shared/ui/plain-button'
import { useCurrentRequestRead } from './useCurrentRequestRead'

interface RefusedAnswerProps {
  org: string
  team: string
  teamLabel: string
  recovery: AnswerRecovery
  reason?: string
  /** Said in place of "not accepted", when the decision may have taken effect. */
  title?: string | undefined
  next?: ReactNode
  onRecover: (choiceOnly: boolean) => void
  children: ReactNode
}

/** Both receipts offer the same recovery after the team reports the same outcome. */
export function RefusedAnswer({ org, team, teamLabel, recovery, reason, title, next, onRecover, children }: RefusedAnswerProps) {
  const { t } = useI18n()
  const words = t.requestParts.receipt
  const current = useCurrentRequestRead(org, team, () => onRecover(false))
  const choiceOnly = recovery === 'choiceOnly'
  const wordsRefused = teamLabel.trim() === '' ? words.wordsRefused : words.wordsRefusedBy(teamLabel)
  const action = (
    <PlainButton look="outline" disabled={current.state === 'reading'} onClick={() => {
      if (recovery === 'readCurrent') void current.read()
      else onRecover(choiceOnly)
    }}>{choiceOnly ? words.chooseOnly : recovery === 'readCurrent' ? words.viewCurrent : t.requestParts.decideAgain}</PlainButton>
  )

  return (
    <FramedNotice title={choiceOnly ? wordsRefused : (title ?? words.notAccepted)} reason={choiceOnly ? words.wordsWhy : recovery === 'readCurrent' ? words.currentWhy : reason} actions={<>{action}{next}</>}>
      {current.state === 'failed' ? <p role="status">{words.currentUnreadable}</p> : null}
      {children}
    </FramedNotice>
  )
}
