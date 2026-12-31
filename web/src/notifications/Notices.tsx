import { useQueryClient } from '@tanstack/react-query'
import { useNavigate, useRouterState } from '@tanstack/react-router'
import { useEffect, useRef } from 'react'
import { useApi } from '../api/context'
import { decisionsQuery, devicesQuery } from '../api/queries'
import { useTeamStates } from '@/entities/team'
import { enrollmentOf } from '../device/enrollment'
import { useDeviceKey } from '../device/useDeviceKey'
import { useI18n } from '../i18n'
import { completeOf, useRead } from '@/shared/reading'
import { useToast } from '../shared/Toasts'
import { advance, START, type EngineState } from './engine'
import { navigationOf, readChartOf, shouldTellOs, showOsNotice } from './osNotice'
import { useIsOsNoticeOn } from './osChoice'
import { noticesFor, type NoticeTarget } from './present'
import { conversationOnScreen, conversationReadingOf, decisionStatesOf, deviceKeysOf, teamReadings } from './readings'
import { sentDecisionIds } from '@/entities/outbox'
import { useConversationReadings } from './useConversationReadings'

/**
 * Says in the page what is new for the viewer (docs/glossary.md and `engine.ts` say what that is): reads what the
 * screens already read, and tells the difference to the last reading. It draws nothing of its own. When the viewer
 * has turned it on and the page is hidden, the same notices, in the same words, are also shown by the operating
 * system, and the page keeps reading in the background to have something to show. No notice leaves this browser.
 */
export function Notices() {
  const { t } = useI18n()
  const toast = useToast()
  const api = useApi()
  const key = useDeviceKey()
  const navigate = useNavigate()
  const queryClient = useQueryClient()
  const isOn = useIsOsNoticeOn()
  const { orgs, me } = useTeamStates({ inBackground: isOn })
  // What the notices are made of is what was read: a read that has not answered, or failed, gives the engine nothing to compare.
  const devices = completeOf(useRead({ ...devicesQuery(api), refetchIntervalInBackground: isOn }))
  // The log is asked for once the viewer is known (app/readAhead.ts): asked for before, it would be read twice.
  const decisions = completeOf(useRead({ ...decisionsQuery(api), enabled: me !== undefined, refetchIntervalInBackground: isOn }))
  const path = useRouterState({ select: (state) => state.location.pathname })
  const state = useRef<EngineState>(START)
  // The conversation on screen is read too: a reply read there is not news again when the page is left.
  const onScreen = conversationOnScreen(path)
  const { wanted, answers: conversations } = useConversationReadings(isOn, onScreen)

  useEffect(() => {
    if (key.status !== 'ready') return
    const own = { deviceKey: key.key.publicKey, canApprove: devices !== undefined && enrollmentOf(key.key.publicKey, devices).status === 'enrolled', sentDecisionIds: sentDecisionIds() }
    const teams = orgs.flatMap(({ teams: refs }) => refs.flatMap(({ state: one }) => (one.status === 'ready' ? [one.team] : [])))
    const read = conversations.flatMap((answer) => (answer === undefined ? [] : [answer]))
    const reading = { teams: teamReadings(orgs), devices: deviceKeysOf(devices), decisions: decisionStatesOf(decisions), conversations: wanted.map((one, index) => conversationReadingOf(one, conversations[index])) }
    const next = advance(state.current, reading, own)
    state.current = next.state
    const tellOs = shouldTellOs()
    const isDevicesScreen =
      // Stryker disable next-line ConditionalExpression: `/devices` only redirects to `/settings`, which is checked after it, so no test stops at the one render before the redirect.
      path === '/devices' ||
      path === '/settings'
    // A title leaves the page for the operating system's notification centre and lock screen only when the node, which has answered, does not hide titles: nothing is shown on a guess.
    const isTitleShown = me !== undefined && me.hidesTitles !== true
    const open = (target: NoticeTarget): void => void navigate(navigationOf(target, readChartOf(queryClient)))
    for (const notice of noticesFor(next.events, { teams, devices, decisions, conversations: read }, t, { onDevices: isDevicesScreen, onConversation: onScreen })) {
      toast(notice.message, notice.tone)
      if (tellOs) showOsNotice(notice, t.app.name, open, { isTitleShown })
    }
    // Only a new answer can make news; the same answers read again make none.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [orgs, devices, decisions, conversations, key.status])

  return null
}
