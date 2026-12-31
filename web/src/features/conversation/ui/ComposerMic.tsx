import { useEffect, useMemo, type ComponentProps } from 'react'
import { useI18n } from '@/i18n'
import { IconButton } from '@/icons/IconButton'
import { onDemand, useOnDemand } from '@/shared/lib/loading'
import { recognitionIn } from '@/shared/lib/recognitionIn'
import { useToast } from '@/shared/Toasts'
import type ComposerVoice from './ComposerVoice'

/** The microphone with the recognition: not for a browser that has none, and not before the conversation is drawn. */
const fieldMic = onDemand(async () => (await import('./ComposerVoice')).default)

/**
 * The microphone beside the message. Its place is kept while its files come, so that the field does not change its width under the words; where they do not come it stands there all the same,
 * and a press asks for them again.
 */
export function ComposerMic(props: ComponentProps<typeof ComposerVoice>) {
  const { t } = useI18n()
  const toast = useToast()
  const hasRecognition = useMemo(() => recognitionIn(window) !== undefined, [])
  const { part: Mic, failures, ask } = useOnDemand(fieldMic)
  useEffect(() => {
    if (hasRecognition) ask()
  }, [hasRecognition, ask])
  // The first load is nobody's press: only one that was pressed for says that it failed.
  useEffect(() => {
    if (failures > 1) toast(t.app.pageLoad.partFailed, 'error')
  }, [failures, toast, t])
  if (!hasRecognition) return null
  if (Mic !== undefined) return <Mic {...props} />
  return failures > 0 ? <IconButton icon="mic" onClick={ask} /> : <span className="icon-button" style={{ visibility: 'hidden' }} aria-hidden="true" />
}
