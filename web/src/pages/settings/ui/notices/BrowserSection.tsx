import { ApiError } from '@/api/errors'
import { failureText } from '@/api/failure'
import { SignInExpiredError } from '@/api/session'
import { quotableReason } from '@/api/writeFailure'
import { useI18n } from '@/i18n'
import type { Messages } from '@/i18n/en'
import { isOsNoticeOn, useOsNotices } from '@/notifications/osChoice'
import { PushWorkerTimeoutError, type WebPushControl } from '../../model/useWebPush'
import { Button } from '@/shared/ui/button'
import { browserHere } from '@/shared/lib/browserHere'
import { SwitchRow } from '@/shared/ui/switch-row'
import { ReadFailed } from '@/shared/ui/read-failed'
import { WaitingRows } from '@/shared/ui/waiting-rows'
import { Fold, Nested, Section } from '../parts/Section'
import { Trouble } from '../parts/Trouble'
import { browserNotices, hasPush, type ClosedRemark, type Remark } from './browserNotices'
import { setWantsWhenClosed, wantsWhenClosed } from './closedChoice'
import { LoadedHowToAllow } from './LoadedHowToAllow'
import '@/i18n/areas/settingsNotices'

/** Why it could not be changed: the node's failures in the app's words, and what the browser itself refused as the browser says it. */
function reasonOf(t: Messages, error: Error): string {
  if (error instanceof PushWorkerTimeoutError) return t.settingsNotices.workerTimedOut
  if (error instanceof ApiError || error instanceof SignInExpiredError || error instanceof TypeError) return failureText(t, error)
  return t.settingsNotices.because(quotableReason(error.message))
}

function Said({ remark }: { remark: Remark }) {
  const text = useI18n().t.settingsNotices
  if (remark !== 'blocked') return text[remark]
  return (
    <Trouble what={text.blocked} isWide={browserHere() !== 'safari' && browserHere() !== 'other'}>
      <LoadedHowToAllow />
    </Trouble>
  )
}

function ClosedSaid({ remark }: { remark: ClosedRemark }) {
  const { t, fmt } = useI18n()
  const text = t.settingsNotices
  switch (remark.kind) {
    case 'stale':
      return <Trouble what={text.stale}>{text.staleWhy}</Trouble>
    case 'late':
      return <Trouble what={text.late}>{text.lateWhy(fmt.dateTime(remark.failure.at), remark.company ?? text.someCompany)}</Trouble>
    case 'notOn':
      return <Trouble what={text.notOn}>{reasonOf(t, remark.error)}</Trouble>
    case 'notCleared':
      return <Trouble what={text.notCleared}>{reasonOf(t, remark.error)}</Trouble>
    case 'notOff':
      return (
        <Trouble what={text.notOff}>
          {reasonOf(t, remark.error)} {text.notOffStill}
        </Trouble>
      )
  }
}

/** Whether this browser is told what is new, and whether it is while Agency is closed too. */
export function BrowserSection({ webPush }: { webPush: WebPushControl }) {
  const text = useI18n().t.settingsNotices
  const os = useOsNotices()
  const now = browserNotices(os, webPush)
  if (now.kind === 'loading') return <WaitingRows count={1} />
  const isChanging = webPush.changingTo !== undefined
  if (now.kind === 'unread') return <Section>
    <ReadFailed error={now.error} onRetry={webPush.readAgain} />
    {now.canTurnOff ? <Button variant="outline" disabled={isChanging} onClick={() => {
      setWantsWhenClosed(false)
      webPush.turnOff()
    }}>{text.stopWhenClosed}</Button> : null}
  </Section>

  const turn = async (isWanted: boolean): Promise<void> => {
    if (isChanging) return
    if (!isWanted) {
      os.turnOff()
      if (hasPush(webPush.state)) webPush.turnOff()
      return
    }
    // The permission is asked for first, inside the press; the push service needs it too, and asks no second time.
    await os.turnOn()
    if (isOsNoticeOn() && hasPush(webPush.state) && wantsWhenClosed()) webPush.turnOn()
  }
  const turnClosed = async (isWanted: boolean): Promise<void> => {
    if (isChanging) return
    setWantsWhenClosed(isWanted)
    if (isWanted) return webPush.turnOn()
    // A browser that only its push service told goes on being told by the open page.
    if (!os.isOn) await os.turnOn()
    webPush.turnOff()
  }
  const { closed } = now
  const stopped = !now.isOn && closed?.remark?.kind === 'notCleared' ? closed.remark : undefined
  const note = now.remark !== undefined ? <Said remark={now.remark} />
    : stopped === undefined ? undefined : <ClosedSaid remark={stopped} />
  return (
    <Section>
      <SwitchRow label={text.receive} note={note} checked={now.isOn} disabled={!now.canChange} onChange={(isWanted) => void turn(isWanted)} />
      {closed === undefined ? null : (
        <Fold isOpen={now.isOn}>
          <Nested>
            <SwitchRow label={text.whenClosed} note={closed.remark === undefined || stopped !== undefined ? undefined : <ClosedSaid remark={closed.remark} />} checked={closed.isOn} onChange={(isWanted) => void turnClosed(isWanted)} />
          </Nested>
          <Fold isOpen={closed.remark?.kind === 'stale'}>
            <div className="settings-mend">
              <Button variant="outline" size="sm" onClick={webPush.turnOn}>
                {text.resume}
              </Button>
            </div>
          </Fold>
        </Fold>
      )}
    </Section>
  )
}
