import { ApiError } from '@/api/client'
import { useApi } from '@/api/context'
import { metricsQuery } from '@/api/lazyQueries/metrics'
import { useI18n } from '@/i18n'
import { errorOf } from '@/reading/reading'
import { useRead } from '@/reading/useRead'
import { setLatencyShown, setTrying, useIsLatencyShown, useIsTrying } from '@/shared/lib/trials'
import { Item, ItemContent, ItemTitle } from '@/shared/ui/item'
import { SwitchRow } from '@/shared/ui/switch-row'
import type { SettingsContext } from '../../model/row'
import { Branch, Fold, Nested, Section } from '../parts/Section'
import { ChoiceLooks } from './ChoiceLooks'
import '@/i18n/areas/settingsDeveloper'

/**
 * The way to the page of the latency. The measurements are the owner's: who the node refuses them to has no such line, and until it has answered there is none, so that it never
 * shows and goes. A member hosted by the node is not to be seen asking.
 */
function LatencySwitch() {
  const text = useI18n().t.settingsDeveloper
  const isShown = useIsLatencyShown()
  const metrics = useRead(metricsQuery(useApi(), 1))
  if (metrics.status === 'loading') return null
  const error = metrics.status === 'unreadable' ? errorOf(metrics.failures) : undefined
  if (error instanceof ApiError && error.status === 403) return null
  return (
    <Branch>
      <SwitchRow label={text.showLatency} note={text.latencyNote} checked={isShown} onChange={setLatencyShown} />
    </Branch>
  )
}

/** Turning it off brings back what everybody sees. */
export function DeveloperSection({ context }: { context: SettingsContext }) {
  const text = useI18n().t.settingsDeveloper
  const isTrying = useIsTrying()
  return (
    <Section>
      <SwitchRow label={text.use} note={text.onlyHere} checked={isTrying} onChange={setTrying} />
      <Fold isOpen={isTrying}>
        <Nested>
          {isTrying && context.isMember ? <LatencySwitch /> : null}
          <Branch>
            <Item>
              <ItemContent>
                <ItemTitle>{text.choice}</ItemTitle>
              </ItemContent>
            </Item>
            <Nested>
              <Branch>
                <ChoiceLooks />
              </Branch>
            </Nested>
          </Branch>
        </Nested>
      </Fold>
    </Section>
  )
}
