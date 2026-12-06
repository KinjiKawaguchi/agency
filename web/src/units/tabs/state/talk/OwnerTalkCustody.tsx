import '../../../../i18n/areas/teamTalk'
import { useEffect, useRef, useState } from 'react'
import { useMutation, useQueryClient } from '@tanstack/react-query'
import type { TabProps } from '../..'
import type { Me } from '../../../../api/clientApi'
import { useApi } from '../../../../api/context'
import { ApiError } from '../../../../api/errors'
import { MalformedAnswer } from '../../../../api/malformedAnswer'
import { meQuery } from '../../../../api/queries'
import { useI18n } from '../../../../i18n'
import { completeOf } from '../../../../reading/reading'
import { useRead } from '../../../../reading/useRead'
import { BROWSERS_TOO, HARDWARE_ONLY, letsBrowsers, talkCustodyCalls } from './talkCustodyChanges'

/**
 * Who may write to the team's agents, as the org's definition says it (the chart's `team.talkCustody`), and the owner's change of it. A change that lets browsers write
 * waits for the root key's signature with presence; the setting shown stays the chart's until the signed version is read, never the one asked for.
 */
export default function OwnerTalkCustody({ org, chart, unit }: TabProps) {
  const { t } = useI18n()
  const api = useApi()
  const client = useQueryClient()
  const team = chart.units.find(one => one.id === unit)?.team
  if (team === undefined) throw new MalformedAnswer('talk custody of a unit that is no team')
  const held = heldTalk(completeOf(useRead(meQuery(api))), org, unit)
  const waiting = held !== undefined
  const wasWaiting = useRef(waiting)
  useEffect(() => {
    if (wasWaiting.current && !waiting) void client.invalidateQueries({ queryKey: ['org-chart', org] })
    wasWaiting.current = waiting
  }, [waiting, client, org])
  const mutation = useMutation({
    mutationFn: (browsers: boolean) => api.calls(talkCustodyCalls).set(org, unit, browsers ? BROWSERS_TOO : HARDWARE_ONLY),
    onSuccess: answer => {
      void client.invalidateQueries({ queryKey: ['me'] })
      if (answer.kind === 'changed') void client.invalidateQueries({ queryKey: ['org-chart', org] })
    },
    retry: false,
  })
  const browsers = letsBrowsers(team.talkCustody)
  const now = team.talkCustody === undefined ? t.teamTalk.orgSaysNothing : browsers ? t.teamTalk.browsersToo : t.teamTalk.hardwareOnly
  const refused = mutation.error instanceof ApiError && (mutation.error.status === 403 || mutation.error.status === 404)
  return <div className="us-custody" role="group" aria-label={t.teamTalk.title}>
    <div className="us-h">{t.teamTalk.title}</div>
    <p>{now}</p>
    {waiting ? <HeldChange letsBrowsers={letsBrowsers(held.custody)} /> : <>
      <TalkFailure error={mutation.error} />
      {browsers ? null : <p>{t.teamTalk.browserCaution}</p>}
      <button className="btn" disabled={mutation.isPending || refused} onClick={() => mutation.mutate(!browsers)}>
        {browsers ? t.teamTalk.onlyHardware : t.teamTalk.letBrowsers}
      </button>
    </>}
  </div>
}

/** A change waiting for the root key: what it does once signed, and the command that signs it. No control: the node has no way to withdraw a held change. */
function HeldChange({ letsBrowsers }: { letsBrowsers: boolean }) {
  const { t } = useI18n()
  const [isCopied, setIsCopied] = useState(false)
  const copy = () => {
    void navigator.clipboard?.writeText('agency root-sign').then(() => setIsCopied(true), () => undefined)
  }
  return <div role="status" className="us-custody-held">
    <p>{letsBrowsers ? t.teamTalk.waitingBrowsers : t.teamTalk.waitingHardware}</p>
    <p>{t.teamTalk.signOn}</p>
    <div className="us-custody-cmd">
      <code>agency root-sign</code>
      <button type="button" className="btn quiet" onClick={copy}>{t.teamTalk.copy}</button>
    </div>
    {isCopied ? <p className="hint">{t.teamTalk.copied}</p> : null}
  </div>
}

function TalkFailure({ error }: { error: Error | null }) {
  const { t } = useI18n()
  if (error === null) return null
  if (error instanceof ApiError && error.status === 503) return <p role="status" className="muted">{t.teamTalk.busy}</p>
  const message = error instanceof ApiError && error.status >= 400 && error.status < 500 ? t.teamTalk.refused(error.message) : error.message
  return <p role="alert">{message}</p>
}

/** The newest held change of who may write to `team`'s agents, from the owner's desk. */
export const heldTalk = (me: Me | undefined, org: string, team: string) =>
  me?.rootChanges?.filter(one => one.org === org && one.team === team && one.kind === 'setTalkCustody').at(-1)
