import type { ComponentProps } from 'react'
import { Choice } from '@/shared/ui/choice'
import { Item, ItemActions, ItemContent, ItemTitle } from '@/shared/ui/item'

/** A setting that is one of several: its name, and the choice at the end of the line. */
export function ChoiceRow<Value extends string>(props: ComponentProps<typeof Choice<Value>>) {
  return (
    <Item>
      <ItemContent>
        <ItemTitle>{props.label}</ItemTitle>
      </ItemContent>
      <ItemActions>
        <Choice {...props} />
      </ItemActions>
    </Item>
  )
}
