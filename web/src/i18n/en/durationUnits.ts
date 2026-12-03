/**
 * The units a duration is written in after its number (`45m`, `3h`, `2d`; `evaluation/duration.ts`). An area of their own: every screen that shows a lead time or a KPI's
 * figure reads them, and none of those needs the rest of the evaluation's words.
 */
export const durationUnits = { minute: 'm', hour: 'h', day: 'd' } as const

// This file's areas of the catalog, added to the type of the whole of it where they are written: no list of areas is kept anywhere else.
declare module '../words' {
  interface EnglishWords {
    durationUnits: typeof durationUnits
  }
}
