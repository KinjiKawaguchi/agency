import type { ReactNode } from 'react'

/** A dashed circle marks a seat or work that no one holds. The tree puts a person icon in the circle of a vacant seat. */
export function SeatCircle({ size, children }: { size: number; children?: ReactNode }) {
  return <span className="seat-circle" style={{ width: size, height: size }} aria-hidden="true">{children}</span>
}
