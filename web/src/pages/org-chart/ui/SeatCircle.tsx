/** What a seat, or work that no one holds, has in place of a face: an empty circle drawn dashed, since no one has taken the place. */
export function SeatCircle({ size }: { size: number }) {
  return <span className="seat-circle" style={{ width: size, height: size }} aria-hidden="true" />
}
