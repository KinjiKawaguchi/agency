// What a place of a request's page is, as a draft, a comment's line and the relay's list name it (docs/protocol.md, "Places and the page's recommendation").

/** A place of the page: the id of its element and the words of its heading. */
export interface Place {
  id: string
  heading: string
}

/** The form of a place's id: the relay lists no other, and a comment's line names no other. */
export const PLACE_ID = /^[A-Za-z0-9][A-Za-z0-9_-]{0,99}$/
