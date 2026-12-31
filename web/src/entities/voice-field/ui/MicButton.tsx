import { Icon } from '@/icons/Icon'
import type { Voice } from '@/shared/voice-recognition'
import './voiceField.css'

interface MicButtonProps {
  state: Voice['state']
  /** What a press does, for the pointer and for a screen reader. */
  label: string
  onPress: () => void
}

/** The microphone of a field: its icon, and bars that move while the browser listens. It is one button in every state, never another in its place. */
export function MicButton({ state, label, onPress }: MicButtonProps) {
  const isListening = state === 'listening'
  return (
    <button type="button" className={isListening ? 'icon-button is-listening' : 'icon-button'} title={label} aria-label={label} aria-pressed={isListening} disabled={state === 'starting'} onClick={onPress}>
      {isListening ? <span className="voice-bars" aria-hidden="true"><i /><i /><i /><i /><i /></span> : <Icon name="mic" />}
    </button>
  )
}
