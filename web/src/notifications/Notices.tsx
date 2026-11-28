import { useQueries, useQuery } from '@tanstack/react-query'
import { useNavigate, useRouterState } from '@tanstack/react-router'
import { useEffect, useRef } from 'react'
import { useApi } from '../api/context'
import { conversationQuery, conversationsQuery, decisionsQuery, devicesQuery, useTeamStates } from '../api/queries'
import { enrollmentOf } from '../device/enrollment'
import { useDeviceKey } from '../device/useDeviceKey'
import { useI18n } from '../i18n'
import { useToast } from '../shared/Toasts'
import { advance, START, type EngineState } from './engine'
import { navigationOf, shouldTellOs, showOsNotice } from './osNotice'
import { useOsNotices } from './osChoice'
import { noticesFor, type NoticeTarget } from './present'
import { useTalkAccess } from '../talk/useTalkAccess'
import { conversationOnScreen, conversationReadingOf, conversationsToRead, decisionStatesOf, deviceKeysOf, teamReadings } from './readings'
import { sentDecisionIds } from './sent'

/** How soon the conversations awaiting a reply are read again, and how often the list that says which they are. The Talk page reads its own the same way. */
const AWAITING_MS = 3_000
const CONVERSATIONS_MS = 15_000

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
  const { isOn } = useOsNotices()
  const { orgs, me } = useTeamStates({ inBackground: isOn })
  const devices = useQuery({ ...devicesQuery(api), refetchIntervalInBackground: isOn })
  const decisions = useQuery({ ...decisionsQuery(api), refetchIntervalInBackground: isOn })
  const path = useRouterState({ select: (state) => state.location.pathname })
  const state = useRef<EngineState>(START)
  // The conversations with agents: those awaiting a reply, and the one on screen (a reply read there is not news again when the page is left). Only
  // the owner's node that lists `agentMessages` is asked, as the Talk page is.
  const talk = useTalkAccess()
  const isTalk = talk.status === 'available'
  const list = useQuery({ ...conversationsQuery(api), enabled: isTalk, refetchInterval: CONVERSATIONS_MS, refetchIntervalInBackground: isOn })
  const onScreen = conversationOnScreen(path)
  const wanted = isTalk ? conversationsToRead(list.data, onScreen) : []
  const conversations = useQueries({
    queries: wanted.map((one) => ({ ...conversationQuery(api, one.org, one.team, one.talkWith), refetchInterval: AWAITING_MS, refetchIntervalInBackground: isOn })),
    combine: (results) => results.map((one) => one.data),
  })

  useEffect(() => {
    if (key.status !== 'ready') return
    const own = { deviceKey: key.key.publicKey, canApprove: devices.data !== undefined && enrollmentOf(key.key.publicKey, devices.data).status === 'enrolled', sentDecisionIds: sentDecisionIds() }
    const teams = orgs.flatMap(({ teams: refs }) => refs.flatMap(({ state: one }) => (one.status === 'ready' ? [one.team] : [])))
    const read = conversations.flatMap((answer) => (answer === undefined ? [] : [answer]))
    const reading = { teams: teamReadings(orgs), devices: deviceKeysOf(devices.data), decisions: decisionStatesOf(decisions.data), conversations: wanted.map((one, index) => conversationReadingOf(one, conversations[index])) }
    const next = advance(state.current, reading, own)
    state.current = next.state
    const tellOs = shouldTellOs()
    // A title leaves the page for the operating system's notification centre and lock screen only when the node, which has answered, does not hide titles: nothing is shown on a guess.
    const isTitleShown = me !== undefined && me.hidesTitles !== true
    const open = (target: NoticeTarget): void => void navigate(navigationOf(target))
    for (const notice of noticesFor(next.events, { teams, devices: devices.data, decisions: decisions.data, conversations: read }, t, { onDevices: path === '/devices', onConversation: onScreen })) {
      toast(notice.message, notice.tone)
      if (tellOs) showOsNotice(notice, t.app.name, open, { isTitleShown })
    }
    // Only a new answer can make news; the same answers read again make none.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [orgs, devices.data, decisions.data, conversations, key.status])

  return null
}
