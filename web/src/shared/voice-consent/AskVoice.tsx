import { useI18n } from '@/i18n'
import '@/i18n/areas/voiceConsent'
import { browserHere } from '@/shared/lib/browserHere'
import { AlertDialog, AlertDialogAction, AlertDialogCancel, AlertDialogContent, AlertDialogDescription, AlertDialogFooter, AlertDialogHeader, AlertDialogTitle } from '@/shared/ui/alert-dialog'
import type { VoiceQuestionProps } from './VoiceQuestion'
import { useHeldInside } from './useHeldInside'
import { WhereItGoes } from './WhereItGoes'

/** Asks whether the speech may go to the company that turns it into text, by its name where the browser says its own. The focus starts on the button that changes nothing. */
export function AskVoice({ isOpen, onClose, onAgree }: VoiceQuestionProps) {
  const { t } = useI18n()
  const text = t.voiceConsent
  const held = useHeldInside(isOpen, onClose)
  const { browser, company } = text.who[browserHere()]
  return (
    <div className="contents" {...held}>
      <AlertDialog open={isOpen} onOpenChange={(next) => (next ? undefined : onClose())}>
        <AlertDialogContent>
          <AlertDialogHeader>
            <AlertDialogTitle>{text.title(company)}</AlertDialogTitle>
            <WhereItGoes company={company} />
            <AlertDialogDescription>{text.about(browser, company)}</AlertDialogDescription>
          </AlertDialogHeader>
          <AlertDialogFooter>
            <AlertDialogCancel>{text.cancel}</AlertDialogCancel>
            <AlertDialogAction onClick={onAgree}>{text.agree}</AlertDialogAction>
          </AlertDialogFooter>
        </AlertDialogContent>
      </AlertDialog>
    </div>
  )
}
