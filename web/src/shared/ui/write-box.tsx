import type { ComponentProps, ReactNode } from 'react'
import { IconButton } from '@/icons/IconButton'
import { cn } from './plain-cn'
import { Textarea } from './textarea'
import './write-box.css'

interface WriteBoxProps {
  /** The field (`WriteField`). */
  children: ReactNode
  /** The microphone; none where the browser recognizes no speech. */
  voice: ReactNode
  /** The button that sends (`WriteSend`); none where nothing can be sent from. */
  send: ReactNode
  /** Hears the keys of every control in the box, and of what these draw elsewhere on the page. */
  onKeyDown?: ComponentProps<'div'>['onKeyDown']
}

/**
 * The box where one writes: the field, the microphone and the button that sends, in one frame that takes the focus of the field as its own. It draws them and hands on what is pressed. What may be
 * sent, and what is sent, the page that draws it decides.
 */
function WriteBox({ children, voice, send, onKeyDown }: WriteBoxProps) {
  return (
    <div data-slot="write-box" onKeyDown={onKeyDown}>
      {children}
      {voice}
      {send}
    </div>
  )
}

/** The field of the box. It starts as one line and grows with the words. */
function WriteField({ className, ...props }: ComponentProps<typeof Textarea>) {
  return <Textarea rows={1} className={cn('write-field', className)} {...props} />
}

/** The button that sends, by its word; `hint` is what the pointer is told where that says more, such as the key that sends too. */
function WriteSend({ label, ...props }: Omit<ComponentProps<typeof IconButton>, 'icon' | 'className'> & { label: string }) {
  return <IconButton icon="send" className="write-send" label={label} {...props} />
}

export { WriteBox, WriteField, WriteSend }
