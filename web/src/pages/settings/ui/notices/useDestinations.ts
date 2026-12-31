import { useMutation, useQueryClient } from '@tanstack/react-query'
import { useEffect } from 'react'
import { destinationCalls } from '@/api/calls/destinations'
import { useApi } from '@/api/context'
import { pushSubscriptionsQuery, pushTokensQuery } from '@/api/lazyQueries/destinations'
import { DESTINATIONS_KEY } from '@/api/queries'
import { writeFailureText } from '@/api/writeFailure'
import { useI18n } from '@/i18n'
import { compareNewestFirst } from '@/i18n/instant'
import type { WebPushControl } from '../../model/useWebPush'
import { errorOf, type Reading } from '@/reading/reading'
import { useRead } from '@/reading/useRead'
import { useToast } from '@/shared/Toasts'
import '@/i18n/areas/settingsNotices'

/** One place the node sends notifications to: a browser's subscription or an app's token, as the node lists it. */
export interface Destination {
  kind: 'browser' | 'app'
  id: string
  label: string
  registeredAt: string
}

export type Destinations = { kind: 'loading' } | { kind: 'failed'; error: Error } | { kind: 'read'; list: readonly Destination[] }

/** Every browser and app the node sends notifications to, the newest first, and the way to stop them to one. */
export function useDestinations(webPush: WebPushControl) {
  const { t } = useI18n()
  const text = t.settingsNotices
  const api = useApi()
  const queryClient = useQueryClient()
  const toast = useToast()
  const browsers = useRead(pushSubscriptionsQuery(api))
  const apps = useRead(pushTokensQuery(api))
  const readAgain = () => queryClient.invalidateQueries({ queryKey: DESTINATIONS_KEY })
  // This browser turning its notices on or off changes the list: it is read again at once, not at the next poll.
  const thisBrowserNow = webPush.state.kind === 'on' ? webPush.state.id : webPush.state.kind
  useEffect(() => {
    void queryClient.invalidateQueries({ queryKey: DESTINATIONS_KEY })
  }, [queryClient, thisBrowserNow])
  const stop = useMutation({
    mutationFn: (destination: Destination) => (destination.kind === 'browser' ? api.removePushSubscription(destination.id) : api.calls(destinationCalls).removePushToken(destination.id)),
    onSuccess: (_done, destination) => toast(text.stopped(destination.label)),
    onError: (failure) => toast(writeFailureText(t, text.stopFailed, failure), 'error'),
    onSettled: readAgain,
  })
  return { destinations: destinationsOf(browsers, apps), stop, readAgain }
}

type Listed = readonly Omit<Destination, 'kind'>[]

function destinationsOf(browsers: Reading<{ subscriptions: Listed }>, apps: Reading<{ tokens: Listed }>): Destinations {
  if (browsers.status === 'unreadable') return { kind: 'failed', error: errorOf(browsers.failures) }
  if (apps.status === 'unreadable') return { kind: 'failed', error: errorOf(apps.failures) }
  if (browsers.status !== 'complete' || apps.status !== 'complete') return { kind: 'loading' }
  const list = [
    ...browsers.value.subscriptions.map(({ id, label, registeredAt }): Destination => ({ kind: 'browser', id, label, registeredAt })),
    ...apps.value.tokens.map(({ id, label, registeredAt }): Destination => ({ kind: 'app', id, label, registeredAt })),
  ]
  return { kind: 'read', list: list.sort((first, second) => compareNewestFirst(first.registeredAt, second.registeredAt)) }
}
