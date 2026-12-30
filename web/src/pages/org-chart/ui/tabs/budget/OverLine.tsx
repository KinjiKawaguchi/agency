import { AlertMark } from '@/shared/ui/alert-mark'

/** One line that says an amount is past its budget, and by how much. */
export function OverLine({ children }: { children: string }) {
  return (
    <p className="budget-over">
      <AlertMark />
      <b>{children}</b>
    </p>
  )
}
