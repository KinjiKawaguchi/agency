import type { ButtonHTMLAttributes, Ref } from 'react'
import { useI18n } from '../i18n'
import { Icon } from './Icon'
import type { IconName } from './registry'
import { PlainButton } from '../shared/ui/plain-button'
import '../i18n/areas/core'

interface IconButtonProps extends Omit<ButtonHTMLAttributes<HTMLButtonElement>, 'title' | 'aria-label' | 'children' | 'type'> {
  icon: IconName
  ref?: Ref<HTMLButtonElement>
  /** A button, unless it sends the form it is in (the composer's send, which Enter sends too). */
  type?: 'button' | 'submit'
  /** What the button does, when the icon's own word is not it (the word of the filter that is removed, say); the word of the icon otherwise. */
  label?: string
  /** What the pointer is told, where it says more than the word: the key that does the same, say. */
  hint?: string
}

/**
 * A button that holds an icon and no word: the word is its title and its aria-label, so there is never one without. By default it is the glossary word of the icon (`t.icons.words`: one
 * meaning, one word). A touch target of 44 px on a phone, around a drawing of 20 px.
 */
export function IconButton({ icon, label, hint, type = 'button', className, ...rest }: IconButtonProps) {
  const { t } = useI18n()
  const word = label ?? t.icons.words[icon]
  return (
    <PlainButton look="bare" data-slot="icon-button" {...rest} type={type} className={`icon-button${className === undefined ? '' : ` ${className}`}`} title={hint ?? word} aria-label={word}>
      <Icon name={icon} />
    </PlainButton>
  )
}
