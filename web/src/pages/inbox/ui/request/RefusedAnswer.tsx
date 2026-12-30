import '@/i18n/areas/requestParts'
import type { ReactNode } from 'react'
import { useI18n } from '@/i18n'
import type { AnswerRecovery } from '@/outbox/answerRefusal'
import { FramedNotice } from '@/shared/ui/framed-notice'
import { PlainButton } from '@/shared/ui/plain-button'
import { useCurrentRequestRead } from './useCurrentRequestRead'

interface RefusedAnswerProps {
  org: string
  team: string
  teamLabel: string
  recovery: AnswerRecovery
  onRecover: (choiceOnly: boolean) => void
  children: ReactNode
}

/** Both receipts offer the same recovery after the team reports the same outcome. */
export function RefusedAnswer({ org, team, teamLabel, recovery, onRecover, children }: RefusedAnswerProps) {
  const { t } = useI18n()
  const words = t.requestParts.receipt
  const current = useCurrentRequestRead(org, team, () => onRecover(false))
  const choiceOnly = recovery === 'choiceOnly'
  const wordsRefused = teamLabel.trim() === '' ? words.wordsRefused : words.wordsRefusedBy(teamLabel)
  const action = (
    <PlainButton look="outline" disabled={current.state === 'reading'} onClick={() => {
      if (choiceOnly) onRecover(true)
      else void current.read()
    }}>{choiceOnly ? words.chooseOnly : words.viewCurrent}</PlainButton>
  )

  return (
    <FramedNotice title={choiceOnly ? wordsRefused : words.notAccepted} reason={choiceOnly ? words.wordsWhy : words.currentWhy} actions={action}>
      {current.state === 'failed' ? <p role="status">{words.currentUnreadable}</p> : null}
      {children}
    </FramedNotice>
  )
}
