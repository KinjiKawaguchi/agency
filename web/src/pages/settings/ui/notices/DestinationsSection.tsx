import { useI18n } from '@/i18n'
import type { WebPushControl } from '@/shared/web-push'
import { Badge } from '@/shared/ui/badge'
import { Button } from '@/shared/ui/button'
import { Item, ItemActions, ItemContent, ItemDescription, ItemTitle } from '@/shared/ui/item'
import { ReadFailed } from '@/widgets/page-rows'
import { Section } from '../parts/Section'
import { WaitingRows } from '../parts/WaitingRows'
import { useDestinations, type Destination } from './useDestinations'
import '@/i18n/areas/settingsNotices'

/** Every browser and app the node tells what is new, with a way to stop it. This browser's own is turned off by the switch above, which takes its subscription off the browser too. */
export function DestinationsSection({ webPush }: { webPush: WebPushControl }) {
  const { t, fmt } = useI18n()
  const text = t.settingsNotices
  const { destinations, stop, readAgain } = useDestinations(webPush)
  if (destinations.kind === 'loading') {
    return (
      <Section title={text.destinations} icon="devices">
        <WaitingRows count={2} />
      </Section>
    )
  }
  if (destinations.kind === 'failed') {
    return (
      <Section title={text.destinations} icon="devices">
        <ReadFailed error={destinations.error} onRetry={() => void readAgain()} />
      </Section>
    )
  }
  const { list } = destinations
  if (list.length === 0) return null
  const isThisBrowser = ({ kind, id }: Destination): boolean => kind === 'browser' && webPush.state.kind === 'on' && webPush.state.id === id
  // Two of one name are told apart by when they were registered.
  const hasNamesake = ({ label }: Destination): boolean => list.filter((one) => one.label === label).length > 1
  return (
    <Section title={text.destinations} icon="devices">
      <ul className="settings-rows">
        {list.map((destination) => {
          const { kind, id, label, registeredAt } = destination
          const isStopping = stop.isPending && stop.variables.kind === kind && stop.variables.id === id
          return (
            <li key={`${kind}:${id}`}>
              <Item>
                <ItemContent>
                  <ItemTitle>
                    {label}
                    {isThisBrowser(destination) ? <Badge variant="secondary">{text.thisBrowser}</Badge> : null}
                  </ItemTitle>
                  {hasNamesake(destination) ? <ItemDescription>{text.registered(fmt.relative(registeredAt, t.time.justNow))}</ItemDescription> : null}
                </ItemContent>
                {isThisBrowser(destination) ? null : (
                  <ItemActions>
                    <Button variant="outline" size="sm" aria-label={text.stopFor(label)} title={text.comesBack} disabled={isStopping} onClick={() => stop.mutate(destination)}>
                      {text.stop}
                    </Button>
                  </ItemActions>
                )}
              </Item>
            </li>
          )
        })}
      </ul>
    </Section>
  )
}
