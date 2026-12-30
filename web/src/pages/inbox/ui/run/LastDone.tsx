import '@/i18n/areas/oneByOne'
import type { CSSProperties } from 'react'
import { useI18n } from '@/i18n'
import { Icon } from '@/icons/Icon'
import { AlertMark } from '@/shared/ui/alert-mark'
import { PlainButton } from '@/shared/ui/plain-button'
import type { Choice } from './choice'
import { HELD_MS } from './useHeldBack'
import type { Run, Said } from './useRun'

/** The time that is left to take the last answer back, as a ring that runs out. */
function Ring({ since }: { since: number }) {
  const style: CSSProperties = { animationDuration: `${HELD_MS}ms`, animationDelay: `${Math.min(0, since - Date.now())}ms` }
  return (
    <svg className="run-ring" viewBox="0 0 24 24" aria-hidden="true">
      <circle cx="12" cy="12" r="9" />
      <circle cx="12" cy="12" r="9" pathLength="1" style={style} />
    </svg>
  )
}

function Undo({ onPress }: { onPress: () => void }) {
  const { t } = useI18n()
  return (
    <PlainButton look="ghost" onClick={onPress}>
      {t.oneByOne.undo}
      <kbd>Z</kbd>
    </PlainButton>
  )
}

function Held({ choice, onUndo }: { choice: Choice; onUndo: () => void }) {
  const { t } = useI18n()
  return (
    <div className="run-last" role="status">
      <Ring since={choice.madeAt} />
      <span>{choice.said === undefined ? t.oneByOne.replied : t.oneByOne.decided(choice.said)}</span>
      <Undo onPress={onUndo} />
    </div>
  )
}

const Told = ({ said }: { said: Said }) => (
  <div className="run-last" role="status">
    <Icon name="check" />
    <span>{said.words}</span>
    {said.undo === undefined ? null : <Undo onPress={said.undo} />}
  </div>
)

function Failed({ failed, onAgain }: { failed: NonNullable<Run['failed']>; onAgain: () => void }) {
  const { t } = useI18n()
  const { choice, why, canSendAgain } = failed
  return (
    <div className="run-last is-failed" role="alert">
      <AlertMark />
      <span>{choice.said === undefined ? t.oneByOne.notReplied(why) : t.oneByOne.notDecided(choice.said, why)}</span>
      {canSendAgain ? (
        <PlainButton look="outline" onClick={onAgain}>
          {t.oneByOne.again}
        </PlainButton>
      ) : null}
    </div>
  )
}

/** What was just done, for as long as it can be taken back: in the head, where it covers nothing of the next request. An answer that was not sent stays until it is sent again or another is given. */
export function LastDone({ run }: { run: Run }) {
  const { said, held, failed } = run
  return (
    <div className="run-said">
      {failed === undefined ? null : <Failed failed={failed} onAgain={run.again} />}
      {said === undefined ? null : <Told key={said.id} said={said} />}
      {held === undefined || said?.undo !== undefined ? null : <Held key={held.madeAt} choice={held} onUndo={run.undo} />}
    </div>
  )
}
