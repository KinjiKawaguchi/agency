import { useEffect, useRef } from 'react'
import { writeAgainOnceThere, type WriteAgain } from './writeAgain'

const nothing = (): void => undefined

/**
 * The press of a row that gives its words back to the box. The box loads on demand, so a press may be earlier than it: the words then wait, for as long as the row is there, and a second press
 * does not give them twice.
 */
export function useWriteAgain(again: WriteAgain, onTaken: () => void = nothing): () => void {
  const takeBack = useRef(nothing)
  useEffect(() => () => takeBack.current(), [])
  return () => {
    takeBack.current()
    takeBack.current = writeAgainOnceThere(again, onTaken)
  }
}
