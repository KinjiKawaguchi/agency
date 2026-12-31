import { useCallback, useContext, useEffect, useRef, useState } from 'react'
import { createPortal } from 'react-dom'
import { completeOf, useReadDetail } from '@/shared/reading'
import { useBlocker } from '@tanstack/react-router'
import type { DraftBase } from '../../../../../../bindings/DraftBase'
import type { OrgChart } from '@/api/clientApi'
import { useApi } from '@/api/context'
import { draftCalls } from '@/api/calls/orgDraft'
import { writeFailureText } from '@/api/writeFailure'
import { useI18n } from '@/i18n'
import { onDemand, OnDemandPart } from '@/shared/lib/loading'
import { Loading, Skeleton } from '@/shared/Skeleton'
import { PlainButton } from '@/shared/ui/plain-button'
import { DecideSheet } from '@/shared/sheet'
import { AtPlace } from '../tree/AtPlace'
import { Editing, SessionButton, useHold, type DrawTree } from '../tree/Editable'
import { BaseNotice, SettingsPort } from './SettingsPort'
import { Context, useLocalDraft } from './localDraft'
import { editRows, newPlace, previewRows } from './Rows'
import { DraftBar } from './DraftBar'
import '@/i18n/areas/chartEdit'
import './chartEdit.css'

const review = onDemand(() => import('./Review'))

type Props = { canWait: boolean; org: string; chart: OrgChart; leave: () => void; children: DrawTree }

function Session({ base: initial, canWait, org, chart, leave, readAgain, children }: Props & { base: DraftBase; readAgain: (version: number) => void }) {
  const { t } = useI18n()
  const words = t.chartEdit
  const [base, replace] = useState(initial)
  const [checking, check] = useState(false)
  const draft = useLocalDraft(base)
  const editor = useContext(Editing)
  const panel = editor?.panel
  const isEditing = editor?.isOn === true
  const [leaving, setLeaving] = useState(false)
  const dirty = draft.changes.length > 0
  useHold(org, dirty)
  const stale = chart.org !== org || chart.version !== base.definition.version || (initial.definition.version >= base.definition.version && initial.digest !== base.digest) || chart.shape !== 2
  // With no change in it there is nothing to keep of an old base.
  const isBehind = !dirty && chart.org === org && chart.shape === 2 && chart.version > base.definition.version
  useEffect(() => {
    if (isBehind) readAgain(chart.version)
  }, [isBehind, chart.version, readAgain])
  const blocker = useBlocker({
    disabled: !dirty,
    enableBeforeUnload: dirty,
    withResolver: true,
    shouldBlockFn: ({ next, current }) => checking || current.routeId !== next.routeId || Boolean((next.search as { page?: string }).page),
  })
  const cancel = () => blocker.status === 'blocked' ? blocker.reset() : setLeaving(false)
  const discard = () => {
    if (blocker.status === 'blocked') blocker.proceed()
    leave()
  }
  const mark = (unit?: string) => draft.marked.has(unit) ? words.changed : undefined
  return (
    <Context value={draft}>
      {isEditing ? <SessionButton org={org} finish={() => dirty ? editor.turn(false) : leave()} />
        : <SessionButton org={org} start={() => editor?.turn(true)} />}
      {stale || draft.error ? <p role="alert" className="chart-issue">{stale ? words.stale : draft.error}</p> : null}
      {children(stale ? undefined : editor?.team !== undefined ? previewRows : !isEditing ? undefined : {
        ...editRows,
        newPlace: (agent, unit) => newPlace(draft, agent, unit),
        replacedHead: (unit) => draft.changes.some((change) => change.kind === 'setHead' && change.id === unit),
      }, stale || (isEditing && editor?.team === undefined) ? undefined : mark)}
      {panel ? <SettingsPort stale={stale} check={() => check(true)} />
        : <AtPlace place="bar"><DraftBar count={draft.rows.length} check={() => check(true)} discard={isEditing ? undefined : () => setLeaving(true)} /></AtPlace>}
      {checking && <AtPlace place="bar"><OnDemandPart source={review} shape={<Loading><Skeleton kind="short" /></Loading>}
        around={(notice) => <>{notice}<PlainButton look="ghost" onClick={() => check(false)}>{words.keep}</PlainButton></>}>
        {({ Review }) => <Review canWait={canWait} stale={stale} close={() => check(false)} done={leave} replace={replace} />}
      </OnDemandPart></AtPlace>}
      {!checking && (leaving || blocker.status === 'blocked') ? createPortal(
        <DecideSheet title={words.discardTitle} onClose={cancel} hasCloseWord={false}>
          <p>{words.unsaved}</p>
          <div className="chart-confirm">
            <PlainButton look="outline" onClick={cancel}>{words.keep}</PlainButton>
            <PlainButton look="primary" onClick={discard}>{words.discard}</PlainButton>
          </div>
        </DecideSheet>, document.body,
      ) : null}
    </Context>
  )
}

/** Pin one base until the editor closes. A refresh of the chart must never silently rebase work in progress; where nothing is changed yet, the base is read again. */
export function ChartEdit(props: Props) {
  const { t } = useI18n()
  const { org, children, leave, canWait } = props
  const api = useApi()
  // stand-in-ok(index): pressing Try again asks for a fresh base
  const [attempt, retry] = useState(0)
  // Once for each version of the chart: a node whose draft is still behind its chart is not asked without end.
  const asked = useRef(0)
  const readAgain = useCallback((version: number) => {
    if (version <= asked.current) return
    asked.current = version
    retry((now) => now + 1)
  }, [])
  const { reading, failure } = useReadDetail({
    queryKey: ['chart-draft-base', org, attempt, canWait],
    queryFn: ({ signal }) => api.calls(draftCalls).draftBase(org, signal, canWait),
    retry: false, staleTime: 'static', gcTime: 0,
  })
  const data = completeOf(reading)
  const valid = data && data.definition.org === org && data.definition.shape === 2 &&
    Number.isSafeInteger(data.definition.version) && Number.isFinite(Date.parse(data.definition.at)) && /^[0-9a-f]{64}$/.test(data.digest)
  if (valid) return <Session key={attempt} base={data} readAgain={readAgain} {...props} />
  return (
    <>
      <SessionButton org={org} finish={leave} />
      <BaseNotice leave={leave} chart={props.chart} failure={failure}>{reading.status === 'loading' ? <Loading><Skeleton kind="short" /></Loading> : (
        <div role="alert" className="chart-issue">
          {failure ? writeFailureText(t, t.chartEdit.unavailable, failure) : t.chartEdit.unavailable}
          <PlainButton look="ghost" onClick={() => retry(attempt + 1)}>{t.chartEdit.again}</PlainButton>
        </div>
      )}</BaseNotice>
      {children()}
    </>
  )
}
