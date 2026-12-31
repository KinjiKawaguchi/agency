import { useI18n } from '@/i18n'
import type { WebPushControl } from '../../model/useWebPush'
import { Badge } from '@/shared/ui/badge'
import { Button } from '@/shared/ui/button'
import { Item, ItemActions, ItemContent, ItemDescription, ItemTitle } from '@/shared/ui/item'
import { ReadFailed } from '@/shared/ui/read-failed'
import { WaitingRows } from '@/shared/ui/waiting-rows'
import { MovingPart, MovingRows } from '../parts/MovingRows'
import { Section } from '../parts/Section'
import { useDestinations, type Destination } from './useDestinations'
import '@/i18n/areas/settingsNotices'

/** Two of one name are told apart by when they were registered. */
const hasNamesake = ({ label }: Destination, list: readonly Destination[]): boolean => list.filter((one) => one.label === label).length > 1
const keyOf = ({ kind, id }: Destination): string => `${kind}:${id}`

/** Every browser and app the node tells what is new, with a way to stop it. This browser's own is turned off by the switch above, which takes its subscription off the browser too. */
export function DestinationsSection({ webPush }: { webPush: WebPushControl }) {
  const { t, fmt } = useI18n()
  const text = t.settingsNotices
  const { destinations, stop, readAgain } = useDestinations(webPush)
  const isThisBrowser = ({ kind, id }: Destination): boolean => kind === 'browser' && webPush.state.kind === 'on' && webPush.state.id === id
  return (
    <MovingPart isThere={destinations.kind !== 'read' || destinations.list.length > 0}>
      <Section title={text.destinations} icon="devices">
        {destinations.kind === 'loading' ? (
          <WaitingRows count={2} />
        ) : destinations.kind === 'failed' ? (
          <ReadFailed error={destinations.error} onRetry={() => void readAgain()} />
        ) : (
          <MovingRows items={destinations.list} keyOf={keyOf}>
            {(destination) => (
              <Item>
                <ItemContent>
                  <ItemTitle>
                    {destination.label}
                    {isThisBrowser(destination) ? <Badge variant="secondary">{text.thisBrowser}</Badge> : null}
                  </ItemTitle>
                  {hasNamesake(destination, destinations.list) ? <ItemDescription>{text.registered(fmt.relative(destination.registeredAt, t.time.justNow))}</ItemDescription> : null}
                </ItemContent>
                {isThisBrowser(destination) ? null : (
                  <ItemActions>
                    <Button
                      variant="outline"
                      size="sm"
                      aria-label={text.stopFor(destination.label)}
                      title={text.comesBack}
                      disabled={stop.isPending && keyOf(stop.variables) === keyOf(destination)}
                      onClick={() => stop.mutate(destination)}
                    >
                      {text.stop}
                    </Button>
                  </ItemActions>
                )}
              </Item>
            )}
          </MovingRows>
        )}
      </Section>
    </MovingPart>
  )
}
