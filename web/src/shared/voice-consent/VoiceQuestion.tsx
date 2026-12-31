import { useEffect, useLayoutEffect, useRef } from 'react'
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

/**
 * Puts the focus back where it was before the question, as soon as the question is closed. The dialog does so only once it has faded out, and until then a key would reach neither.
 * A focus that has gone elsewhere stays there.
 */
function useFocusBack(isOpen: boolean): void {
  const before = useRef<Element | null>(null)
  useLayoutEffect(() => {
    const now = document.activeElement
    if (isOpen) {
      before.current = now
      return
    }
    const opener = before.current
    before.current = null
    const isLeft = now === null || now === document.body || now.closest('[role="alertdialog"]') !== null
    if (isLeft && opener instanceof HTMLElement) opener.focus({ preventScroll: true })
  }, [isOpen])
}

/** Whether the audio may be sent away. Files that do not come leave the question unasked, so nothing is agreed to: a notice says so, and the next press asks for them again. */
export function VoiceQuestion({ isOpen, onClose, onAgree }: VoiceQuestionProps) {
  const { t } = useI18n()
  const toast = useToast()
  const { part: AskVoice, failures, ask } = useOnDemand(askVoice)
  useFocusBack(isOpen)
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
