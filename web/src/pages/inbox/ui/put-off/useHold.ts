import { useMutation, useQueryClient } from '@tanstack/react-query'
import { requestHoldCalls } from '@/api/calls/requestHolds'
import { useApi } from '@/api/context'
import { TEAM_KEY } from '@/api/queries'
import { writeFailureText } from '@/api/writeFailure'
import { timestampOf } from '@/device/time'
import type { DeskItem } from '@/entities/request'
import { useI18n } from '@/i18n'
import { useToast } from '@/shared/Toasts'
import '@/i18n/areas/putOff'

/** Puts a request off and takes it back. Nothing is shown before the node has taken it: its team is read again, and what that says is what is drawn. A refusal is told, and the request stays where it is. */
export function useHold({ view, request }: Pick<DeskItem, 'view' | 'request'>) {
  const { t } = useI18n()
  const api = useApi()
  const toast = useToast()
  const queryClient = useQueryClient()
  const calls = api.calls(requestHoldCalls)
  const readAgain = () => queryClient.invalidateQueries({ queryKey: [...TEAM_KEY, view.org, view.team] })
  // One after another for a request: taking it back never passes the putting off it takes back.
  const scope = { id: `hold:${view.org}/${view.team}/${request.id}` }
  const hold = useMutation({
    scope,
    mutationFn: (until: Date | undefined) => calls.hold(view.org, view.team, request.id, until === undefined ? undefined : timestampOf(until)),
    onError: (failure) => toast(writeFailureText(t, t.putOff.notPutOff, failure), 'error'),
    onSettled: readAgain,
  })
  const release = useMutation({
    scope,
    mutationFn: () => calls.takeBack(view.org, view.team, request.id),
    onError: (failure) => toast(writeFailureText(t, t.putOff.notTakenBack, failure), 'error'),
    onSettled: readAgain,
  })
  const isBusy = hold.isPending || release.isPending
  return {
    isBusy,
    /** Answers whether the node took it. */
    putOff: async (until: Date | undefined): Promise<boolean> => {
      if (isBusy) return false
      return hold.mutateAsync(until).then(
        () => true,
        () => false,
      )
    },
    takeBack: (): void => {
      if (!isBusy) release.mutate()
    },
  }
}
