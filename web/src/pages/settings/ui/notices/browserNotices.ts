import type { PushFailure } from '@/api/clientApi'
import type { OsNoticeChoice } from '@/notifications/osChoice'
import type { WebPushControl, WebPushState } from '../../model/useWebPush'

/** What is said under the switch of this browser: what holds for every notice. */
export type Remark = 'blocked' | 'unsupported' | 'onlyOpen'

/** What is said under the switch of the time Agency is closed: those notices go through the browser's push service, so that is where they fail. */
export type ClosedRemark = { kind: 'stale' } | { kind: 'late'; failure: PushFailure; company?: string } | { kind: 'notOn' | 'notOff' | 'notCleared'; error: Error }

export type BrowserNotices =
  | { kind: 'loading' }
  /** Where Web Push stands could not be read, so whether the switch is on is not known. */
  | { kind: 'unread'; error: Error; canTurnOff?: true }
  | {
      kind: 'known'
      isOn: boolean
      canChange: boolean
      remark?: Remark
      /** Whether they come while Agency is closed too; nothing where no push service could bring them. */
      closed?: { isOn: boolean; remark?: ClosedRemark }
    }

/** The browser holds a subscription the node may send to, whatever became of the last wish to change it. */
const isSubscribed = (push: WebPushState): boolean => push.kind === 'on' || push.kind === 'stale' || (push.kind === 'failed' && push.during === 'off')

function closedRemarkOf(push: WebPushState): ClosedRemark | undefined {
  switch (push.kind) {
    case 'on':
      return push.delivery.kind === 'failing' ? { kind: 'late', failure: push.delivery.failure, ...(push.company === undefined ? {} : { company: push.company }) } : undefined
    case 'stale':
      return { kind: 'stale' }
    case 'off':
      return push.cleanupError === undefined ? undefined : { kind: 'notCleared', error: push.cleanupError }
    case 'failed':
      return { kind: push.during === 'off' ? 'notOff' : 'notOn', error: push.error }
    default:
      return undefined
  }
}

/** Whether there is a push service to turn on: a browser without one, or a node without Web Push, tells the viewer only through the open page. */
export const hasPush = (push: WebPushState): boolean => push.kind !== 'unsupported' && push.kind !== 'unavailable'

/**
 * This browser is told in two ways: by the page while it is open and hidden, and by the node through the browser's push service when no page is open. The switch is on when
 * either tells the viewer; the one that hangs from it is the push service's alone.
 */
export function browserNotices(os: Pick<OsNoticeChoice, 'support' | 'isOn'>, push: Pick<WebPushControl, 'state' | 'changingTo'>): BrowserNotices {
  if (push.state.kind === 'failed' && push.state.during === 'read') {
    const { error, canTurnOff } = push.state
    return { kind: 'unread', error, ...(canTurnOff ? { canTurnOff } : {}) }
  }
  if (os.support === 'unsupported') return { kind: 'known', isOn: false, canChange: false, remark: 'unsupported' }
  if (os.support === 'denied' || push.state.kind === 'denied') return { kind: 'known', isOn: false, canChange: false, remark: 'blocked' }
  if (push.state.kind === 'loading') return { kind: 'loading' }
  if (!hasPush(push.state)) return { kind: 'known', isOn: os.isOn, canChange: true, ...(os.isOn ? { remark: 'onlyOpen' } : {}) }
  // While it changes it stands where the viewer put it, and nothing is said of how it stood before.
  if (push.changingTo !== undefined) return { kind: 'known', isOn: os.isOn || push.changingTo === 'on', canChange: true, closed: { isOn: push.changingTo === 'on' } }
  const remark = closedRemarkOf(push.state)
  return { kind: 'known', isOn: os.isOn || isSubscribed(push.state), canChange: true, closed: { isOn: isSubscribed(push.state), ...(remark === undefined ? {} : { remark }) } }
}
