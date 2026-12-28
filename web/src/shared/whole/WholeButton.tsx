import { IconButton } from '@/icons/IconButton'
import './whole.css'

interface WholeButtonProps {
  isWhole: boolean
  /** What the button does while the part has its own size, and while it has the whole window. */
  words: { enter: string; leave: string }
  className?: string
  onToggle: () => void
}

/** Gives a part of a page the whole window, and gives the window back. A phone, which shows one part at a time as it is, has no such button. */
export function WholeButton({ isWhole, words, className, onToggle }: WholeButtonProps) {
  return <IconButton icon={isWhole ? 'unwhole' : 'whole'} label={isWhole ? words.leave : words.enter} className={`whole-button${className === undefined ? '' : ` ${className}`}`} onClick={onToggle} />
}
