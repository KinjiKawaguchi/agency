import { useI18n } from '@/i18n'
import { setTrying, useIsTrying } from '@/shared/lib/trials'
import { Item, ItemContent, ItemTitle } from '@/shared/ui/item'
import { SwitchRow } from '@/shared/ui/switch-row'
import { Branch, Fold, Nested, Section } from '../parts/Section'
import { ChoiceLooks } from './ChoiceLooks'
import '@/i18n/areas/settingsDeveloper'

/** Turning it off brings back what everybody sees. */
export function DeveloperSection() {
  const text = useI18n().t.settingsDeveloper
  const isTrying = useIsTrying()
  return (
    <Section>
      <SwitchRow label={text.use} note={text.onlyHere} checked={isTrying} onChange={setTrying} />
      <Fold isOpen={isTrying}>
        <Nested>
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
