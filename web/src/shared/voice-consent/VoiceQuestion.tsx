import { useEffect } from 'react'
import { useI18n } from '@/i18n'
import { useOnDemand } from '@/shared/lib/loading'
import { useToast } from '@/shared/Toasts'
import { askVoice } from './ask'

export interface VoiceQuestionProps {
  isOpen: boolean
  onClose: () => void
  /** The owner agreed that the browser sends the audio away, for every language. */
  onAgree: () => void
}

/** Whether the audio may be sent away. Files that do not come leave the question unasked, so nothing is agreed to: a notice says so, and the next press asks for them again. */
export function VoiceQuestion({ isOpen, onClose, onAgree }: VoiceQuestionProps) {
  const { t } = useI18n()
  const toast = useToast()
  const { part: AskVoice, failures, ask } = useOnDemand(askVoice)
  useEffect(() => {
    if (isOpen) ask()
  }, [isOpen, ask])
  const isMissing = isOpen && AskVoice === undefined && failures > 0
  useEffect(() => {
    if (!isMissing) return
    toast(t.app.pageLoad.partFailed, 'error')
    onClose()
  }, [isMissing, onClose, toast, t])
  return AskVoice === undefined ? null : <AskVoice isOpen={isOpen} onClose={onClose} onAgree={onAgree} />
}
