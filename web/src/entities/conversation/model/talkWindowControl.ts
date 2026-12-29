import { createContext, useContext } from 'react'

/** The conversation a window shows: the one the node names by its team and its `talkWith`. */
export interface Place {
  org: string
  team: string
  talkWith: string
}

/** What a screen does with the talk window. It is none where there is no window: on the talk page, which has the conversation itself, and for anyone who has no conversations to talk in. */
export interface TalkWindowControl {
  /** Opens the conversation of a place in the window, whatever state the window was in. */
  open: (place: Place) => void
}

const Control = createContext<TalkWindowControl | null>(null)

/** Gives the control to the screens below it; only the talk window does. */
export const TalkWindowControlProvider = Control.Provider

/** The talk window's control, or none where a screen has to open the conversation's page instead. */
export const useTalkWindow = (): TalkWindowControl | null => useContext(Control)
