import { useMutation, useQueryClient } from '@tanstack/react-query'
import { useEffect, useState } from 'react'
import { useApi } from '../api/context'
import { pushSubscriptionsQuery, pushTokensQuery } from '../api/lazyQueries/destinations'
import { aboutQuery, DESTINATIONS_KEY, devicesQuery } from '../api/queries'
import { destinationCalls } from '../api/calls/destinations'
import { useI18n } from '../i18n'
import { compareNewestFirst } from '../i18n/instant'
import type { WebPushControl } from '../pwa/useWebPush'
import { completeOf, type Reading } from '../reading/reading'
import { useRead } from '../reading/useRead'
import { useToast } from '../shared/Toasts'

/** One place the node sends notices to: a browser's subscription or an app's token, as the node lists it. */
interface Destination {
  kind: 'browser' | 'app'
  id: string
  label: string
  registeredAt: string
  /** The device it names; none for a registration that names none. */
  device: string | undefined
}

const messageOf = (failure: unknown): string => (failure instanceof Error ? failure.message : String(failure))

/** The words of a failed read; nothing for one that is read or still being read. */
function failureOf(reading: Reading<unknown>): string | undefined {
  // Stryker disable next-line OptionalChaining: a read of the node that failed holds the failure it was told of, so the chain only types the value.
  return reading.status === 'unreadable' ? reading.failures[0]?.why : undefined
}

/**
 * Every browser and app the node sends notices to, with when it registered and which device it is tied to, and a confirmed way to stop
 * notices to one. A node that ties registrations to devices drops them when a device is removed; this is the way out for the rest,
 * the old ones that name no device, and for any that should not get notices.
 */
export function DestinationsCard({ webPush }: { webPush: WebPushControl }) {
  const { t, fmt } = useI18n()
  const text = t.notices.destinations
  const api = useApi()
  const queryClient = useQueryClient()
  const toast = useToast()
  const browsers = useRead(pushSubscriptionsQuery(api))
  const apps = useRead(pushTokensQuery(api))
  const devices = completeOf(useRead(devicesQuery(api)))
  const about = completeOf(useRead(aboutQuery(api)))
  const [asking, setAsking] = useState<string | undefined>()
  // This browser turning its notices on or off changes the list: it is read again at once, not at the next poll.
  const thisBrowserNow = webPush.state.kind === 'on' ? webPush.state.id : webPush.state.kind
  useEffect(() => {
    void queryClient.invalidateQueries({ queryKey: DESTINATIONS_KEY })
  }, [queryClient, thisBrowserNow])
  const stop = useMutation({
    mutationFn: (destination: Destination) => (destination.kind === 'browser' ? api.removePushSubscription(destination.id) : api.calls(destinationCalls).removePushToken(destination.id)),
    onSuccess: (_done, destination) => {
      toast(text.stopped(destination.label))
      setAsking(undefined)
    },
    onError: (failure) => toast(text.stopFailed(messageOf(failure)), 'error'),
    onSettled: () => queryClient.invalidateQueries({ queryKey: DESTINATIONS_KEY }),
  })
  const browserList = completeOf(browsers)
  const appList = completeOf(apps)
  if (browserList === undefined || appList === undefined) {
    const failure = failureOf(browsers) ?? failureOf(apps)
    return (
      <section className="device-card" aria-labelledby="destinations">
        <h2 className="sub-head" id="destinations">{text.title}</h2>
        {failure === undefined ? <p className="muted">{text.loading}</p> : <p className="empty" role="alert">{text.failed(failure)}</p>}
      </section>
    )
  }
  // The device a registration names can be said only by a node that ties them to devices.
  const ties = about?.capabilities.includes('pushDevice') === true
  const deviceLabels = new Map((devices?.orgs ?? [] /* stand-in-ok(optional): before the devices are read a device is named by its id, not by a label that is not known */).flatMap((org) => org.devices.map((device) => [device.id, device.label] as const)))
  const destinations: Destination[] = [
    ...browserList.subscriptions.map((one): Destination => ({ kind: 'browser', id: one.id, label: one.label, registeredAt: one.registeredAt, device: one.device })),
    ...appList.tokens.map((one): Destination => ({ kind: 'app', id: one.id, label: one.label, registeredAt: one.registeredAt, device: one.device })),
  ].sort((first, second) => compareNewestFirst(first.registeredAt, second.registeredAt))
  // This browser's own registration is turned off in this browser (its subscription is taken off the browser too), not just forgotten by
  // the node: it would register itself again the next time the page opens.
  const isThisBrowser = (destination: Destination): boolean => destination.kind === 'browser' && webPush.state.kind === 'on' && webPush.state.id === destination.id
  const tiedLine = (destination: Destination): string | null => {
    if (!ties) return null
    if (destination.device === undefined) return text.tiedToNone
    const label = deviceLabels.get(destination.device)
    return label === undefined && devices !== undefined ? text.tiedToGone(destination.device) : text.tiedTo(label ?? destination.device)
  }
  return (
    <section className="device-card" aria-labelledby="destinations">
      <h2 className="sub-head" id="destinations">{text.title}</h2>
      <p className="muted">{text.lead}</p>
      {destinations.length === 0 ? <p className="muted">{text.none}</p> : null}
      <ul className="destination-list" aria-labelledby="destinations">
        {destinations.map((destination) => {
          const key = `${destination.kind}:${destination.id}`
          const when = fmt.relative(destination.registeredAt, t.time.justNow)
          const tied = tiedLine(destination)
          return (
            <li key={key}>
              <p>
                <b>{destination.label}</b> <span className="muted">{text.kinds[destination.kind]} · {text.registered(when)}</span>
              </p>
              {tied === null ? null : <p className="muted">{tied}</p>}
              {asking === key ? (
                <div className="device-remove-panel" role="group" aria-label={text.confirmTitle(destination.label)}>
                  <p><b>{text.confirmTitle(destination.label)}</b></p>
                  <p>{text.confirmBody(destination.label, when)}</p>
                  <div className="device-remove-actions">
                    <button className="btn primary" type="button" disabled={stop.isPending} onClick={() => stop.mutate(destination)}>
                      {stop.isPending ? text.stopping : text.confirm}
                    </button>
                    <button className="btn" type="button" disabled={stop.isPending} onClick={() => setAsking(undefined)}>
                      {text.cancel}
                    </button>
                  </div>
                </div>
              ) : isThisBrowser(destination) ? (
                <button className="btn small" type="button" onClick={() => { webPush.turnOff(); void queryClient.invalidateQueries({ queryKey: DESTINATIONS_KEY }) }}>
                  {text.turnOffHere}
                </button>
              ) : (
                <button className="btn small" type="button" aria-label={text.stopFor(destination.label)} onClick={() => setAsking(key)}>
                  {text.stop}
                </button>
              )}
            </li>
          )
        })}
      </ul>
    </section>
  )
}
