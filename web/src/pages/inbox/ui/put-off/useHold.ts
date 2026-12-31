import { useMutation, useQueryClient } from '@tanstack/react-query'
import { useRef } from 'react'
import { requestHoldCalls } from '@/api/calls/requestHolds'
import { useApi } from '@/api/context'
import { holdKey, nextMoment, type MovedTo } from '@/api/moves'
import { TEAM_KEY } from '@/api/queries'
import { requestKey } from '@/api/teams'
import { writeFailureText } from '@/api/writeFailure'
import { timestampOf } from '@/shared/signed-text'
import type { DeskItem } from '@/entities/request'
import { useI18n } from '@/i18n'
import { useOutbox } from '@/entities/outbox'
import { useToast } from '@/shared/Toasts'
import '@/i18n/areas/putOff'

/** The moment of a write that the node does not have: before every reading, so that none is overlaid with it. */
const NOT_TAKEN = 0

interface Write {
  id: string
  into: MovedTo
}

/** What was asked of the node when a request was put off, for whoever goes on from there. */
export interface PuttingOff {
  /** Takes it back, whether or not the node has answered. */
  takeBack: () => void
  /** Whether the node took it, once it has answered or could not be reached. */
  isTaken: Promise<boolean>
}

/**
 * Puts a request off and takes it back. The request moves at the press (`place`), and its team is read again once the node has answered; a refusal, or a node that cannot be reached, moves it
 * back and is told. The button that was pressed leaves the screen with its row: nothing here needs it to stay.
 */
export function useHold({ view, request }: Pick<DeskItem, 'view' | 'request'>) {
  const { t } = useI18n()
  const api = useApi()
  const toast = useToast()
  const queryClient = useQueryClient()
  const { place } = useOutbox()
  const calls = api.calls(requestHoldCalls)
  const key = holdKey(requestKey(view, request))
  const { mutateAsync } = useMutation({
    // One after another for a request: taking it back never passes the putting off it takes back.
    scope: { id: `hold:${view.org}/${view.team}/${request.id}` },
    // With no network it fails and is told, where waiting for one would leave the request moved with nothing sent.
    networkMode: 'always',
    mutationFn: async ({ into: { held } }: Write) => {
      await (held === undefined ? calls.takeBack(view.org, view.team, request.id) : calls.hold(view.org, view.team, request.id, held.until))
      return nextMoment()
    },
    onSuccess: (takenAt, { id, into }) => place(id, { key, into, takenAt }),
    onError: (failure, { id, into }) => {
      place(id, { key, into, takenAt: NOT_TAKEN })
      toast(writeFailureText(t, into.held === undefined ? t.putOff.notTakenBack : t.putOff.notPutOff, failure), 'error')
    },
    onSettled: () => void queryClient.invalidateQueries({ queryKey: [...TEAM_KEY, view.org, view.team] }),
  })
  const write = (into: MovedTo): Promise<boolean> => {
    const id = `hold-${nextMoment()}`
    place(id, { key, into })
    return mutateAsync({ id, into }).then(
      () => true,
      () => false,
    )
  }
  // The control is there for one press: a second one before its row has moved does nothing.
  const isAsked = useRef(false)
  const once = (into: MovedTo): Promise<boolean> | undefined => {
    if (isAsked.current) return undefined
    isAsked.current = true
    return write(into).finally(() => {
      isAsked.current = false
    })
  }
  return {
    /** Nothing where it was pressed already. */
    putOff: (until: Date | undefined): PuttingOff | undefined => {
      const isTaken = once({ held: { at: timestampOf(new Date()), ...(until === undefined ? {} : { until: timestampOf(until) }) } })
      return isTaken === undefined ? undefined : { isTaken, takeBack: () => void write({}) }
    },
    takeBack: (): void => void once({}),
  }
}
