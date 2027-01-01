import { Icon } from '@/icons/Icon'
import type { Voice } from '@/shared/voice-recognition'
import { PlainButton } from '@/shared/ui/plain-button'
import './voiceField.css'

interface MicButtonProps {
  state: Voice['state']
  /** What a press does, for the pointer and for a screen reader. */
  label: string
  onPress: () => void
}

/**
 * The microphone of a field: its icon, and bars that move while the browser listens. It is one button in every state, never another in its place. While the voice starts it takes no press,
 * and is not `disabled`: a browser takes the focus off a disabled button, and the keys that send from the field would no longer reach it.
 */
export function MicButton({ state, label, onPress }: MicButtonProps) {
  const isListening = state === 'listening'
  const isStarting = state === 'starting'
  return (
    <PlainButton look="bare" data-slot="icon-button" className={isListening ? 'icon-button is-listening' : 'icon-button'} title={label} aria-label={label} aria-pressed={isListening} aria-disabled={isStarting} onClick={isStarting ? undefined : onPress}>
      {isListening ? <span className="voice-bars" aria-hidden="true"><i /><i /><i /><i /><i /></span> : <Icon name="mic" />}
    </PlainButton>
  )
}
