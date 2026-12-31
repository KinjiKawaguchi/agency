import { useMutation } from '@tanstack/react-query'
import { useApi } from '@/api/context'
import { ApiError } from '@/api/errors'
import { targetChangeCalls, type TargetChangeAnswer, type TargetRequest } from './targetChanges'

/** One request for a change of a unit's targets at a time. A node that refuses the viewer or no longer has the thing (403, 404) locks the form: asking again changes nothing. */
export function useTargetRequest(org: string, unit: string, onComplete: (answer: TargetChangeAnswer, request: TargetRequest) => void) {
  const api = useApi()
  const mutation = useMutation({
    mutationFn: (request: TargetRequest) => (request.kind === 'clear' ? api.calls(targetChangeCalls).clear(org, unit, request.input) : api.calls(targetChangeCalls).set(org, unit, request.input)),
    onSuccess: (answer, request) => onComplete(answer, request),
    retry: false,
  })
  const isRefused = mutation.error instanceof ApiError && (mutation.error.status === 403 || mutation.error.status === 404)
  const isLocked = mutation.isPending || isRefused
  return {
    isLocked,
    isPending: mutation.isPending,
    error: mutation.error,
    send: (request: TargetRequest) => {
      if (!isLocked) mutation.mutate(request)
    },
    reset: mutation.reset,
  }
}

export type TargetSend = ReturnType<typeof useTargetRequest>
