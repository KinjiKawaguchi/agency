/** What one load test run read for one kind of load (cold or warm): the medians of its runs. */
export interface LoadNumbers {
  firstPaintMs: number
  firstDeskMs: number
  /** The time of the reference work of the same run's browser, which the first desk is measured against (e2e/load.spec.ts). */
  referenceMs: number
}

/**
 * The warm loads, with a second reading of the reference work: cold takes it before each load, warm once before all of them. The second one is written down beside the
 * judged one until main has enough runs to tell which of the two holds still (agency#265); no limit is set from it.
 */
export interface WarmLoadNumbers extends LoadNumbers {
  /** The median of the reference work taken before each warm load. */
  eachReferenceMs: number
}

export interface LoadReading {
  cold: LoadNumbers
  warm: WarmLoadNumbers
}

/** The name an attachment of a test result has when its text is a workflow command for the run's log (e2e/noticeReporter.ts prints it). */
export const NOTICE_ATTACHMENT = 'workflow-notice'

// The escapes a workflow command asks for in its message, as GitHub's own toolkit writes them.
const escapeMessage = (text: string): string => text.replaceAll('%', '%25').replaceAll('\r', '%0D').replaceAll('\n', '%0A')

const kind = (name: string, one: LoadNumbers): string =>
  `${name} firstDeskMs=${Math.round(one.firstDeskMs)} firstPaintMs=${Math.round(one.firstPaintMs)} referenceMs=${Math.round(one.referenceMs)} percentOfReference=${Math.round((100 * one.firstDeskMs) / one.referenceMs)}`

const each = (one: WarmLoadNumbers): string => `eachReferenceMs=${Math.round(one.eachReferenceMs)} percentOfEachReference=${Math.round((100 * one.firstDeskMs) / one.eachReferenceMs)}`

/**
 * The reading of a load test run as a `::notice` workflow command. A notice is an annotation of the check run, which the API serves
 * (`GET /repos/<repo>/check-runs/<id>/annotations`) whether the run passed or not, so the numbers that a limit is set from can be read
 * back from the runs on `main`; the step summary of a passing run is not served by any API. Every number is a whole number.
 */
export function loadNotice(reading: LoadReading): string {
  return `::notice title=Web client load::${escapeMessage(`${kind('cold', reading.cold)}; ${kind('warm', reading.warm)} ${each(reading.warm)}`)}`
}
