/** The words on the course of a KPI's numbers. */
export const kpiTrend = {
  target: (value: string) => `Target ${value}`,
}

// This file's areas of the catalog, added to the type of the whole of it where they are written: no list of areas is kept anywhere else.
declare module '../words' {
  interface EnglishWords {
    kpiTrend: typeof kpiTrend
  }
}
