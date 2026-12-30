import { useEffect, useRef, useState } from 'react'
import { useQueryClient } from '@tanstack/react-query'
import { draftCalls } from '@/api/calls/orgDraft'
import { useApi } from '@/api/context'
import { devicesQuery } from '@/api/queries'
import { custodyIn, deviceIdIn } from '@/device/enrollment'
import { useSettledDeviceKey } from '@/device/useDeviceKey'
import { confirmReview, review, type Channel, type Outcome, type ReviewInput } from './flow'
import { poll } from './progress'

function useChannel(org: string) {
  const api = useApi()
  const client = useQueryClient()
  const settled = useSettledDeviceKey()
  const device = async () => {
    const held = await settled()
    if (held.status !== 'ready') return undefined
    const list = await client.fetchQuery({ ...devicesQuery(api), staleTime: 0, retry: false })
    const id = deviceIdIn(list, held.key.publicKey, org)
    const custody = custodyIn(list, held.key.publicKey, org)
    return id && custody === 'browser' ? { id, key: held.key } : undefined
  }
  return { calls: api.calls(draftCalls), device }
}

function usePrompt(channel: Channel | undefined, input: ReviewInput, state: Outcome, show: (result: Outcome) => void) {
  useEffect(() => {
    const { approval, offer } = state
    if (state.step !== 'waiting' || !approval || !offer || !channel) return
    const { calls, signal } = channel
    const timer = window.setTimeout(async () => {
      try {
        const result = await poll(calls, input.base, approval, signal)
        if (!signal.aborted) show({ ...result, approval, offer })
      } catch (error) {
        if (!signal.aborted) show({ step: 'unknown', error, approval, offer })
      }
    }, 1500)
    return () => window.clearTimeout(timer)
  }, [channel, input, state, show])
}

function useRefresh(state: Outcome, org: string) {
  const client = useQueryClient()
  useEffect(() => {
    if (state.step !== 'signed' && state.step !== 'outdated') return
    for (const queryKey of [['org-chart', org], ['org-definition', org], ['history', org], ['members', org], ['me'], ['devices']]) {
      void client.invalidateQueries({ queryKey })
    }
  }, [client, org, state.step])
}

/** The sheet mounts for one press of Check. Reopening it obtains fresh terms even after a refusal. */
export function useReview(input: ReviewInput, stale: boolean) {
  const [state, show] = useState<Outcome>({ step: 'reading' })
  const [connection] = useState(useChannel(input.base.definition.org))
  const [session] = useState(input)
  const [initiallyStale] = useState(stale)
  const [channel, setChannel] = useState<Channel>()
  const pressed = useRef(false)
  const changed = session.base !== input.base || session.changes !== input.changes || session.canWait !== input.canWait
  useEffect(() => {
    if (initiallyStale) return show({ step: 'outdated' })
    const controller = new AbortController()
    const next = { ...connection, signal: controller.signal }
    setChannel(next)
    void review(session, next).then(
      (result) => { if (!next.signal.aborted) show(result) },
      (error: unknown) => { if (!next.signal.aborted) show({ step: 'failed', error }) },
    )
    return () => controller.abort()
  }, [session, connection, initiallyStale])
  usePrompt(channel, session, state, show)
  useRefresh(state, session.base.definition.org)
  const outdated = (changed || stale) && (state.step === 'ready' || state.step === 'reading')
  const confirm = () => {
    const { offer } = state
    if (pressed.current || outdated || !channel || state.step !== 'ready' || !offer) return
    pressed.current = true
    show({ step: 'sending', offer })
    void confirmReview(session, offer, channel).then(
      (result) => show({ ...result, offer }),
      (error: unknown) => show({ step: 'failed', error, offer }),
    )
  }
  const readAgain = () => show({ ...state, step: 'waiting' })
  return { state: outdated ? { ...state, step: 'outdated' as const } : state, confirm, readAgain }
}
