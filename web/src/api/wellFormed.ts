import { MalformedAnswer } from './malformedAnswer'

// A lone surrogate is half of a character and is no text: a node written in Rust cannot hold one, so one in an answer was made by something that is not the node. A name that holds
// one cannot be written in an address, and the router the pages draw their links with throws when it tries, which a page that drew such a link does not survive; text that holds one
// is drawn as a replacement character by one browser and differently by another. The answer is refused before any screen sees it.
const LONE_SURROGATE = /[\ud800-\udbff](?![\udc00-\udfff])|(?:^|[^\ud800-\udbff])[\udc00-\udfff]/

/** A `JSON.parse` reviver that refuses a name or a text that holds a lone surrogate. */
function refuseLoneSurrogates(key: string, value: unknown): unknown {
  // A reviver meets the texts inside a list or an object before the list or the object, so one that holds a lone surrogate has thrown already: the `typeof` only tells the compiler it is text.
  // Stryker disable next-line ConditionalExpression: the equivalent mutant of a `typeof` that only narrows the type
  if (LONE_SURROGATE.test(key) || (typeof value === 'string' && LONE_SURROGATE.test(value))) throw new MalformedAnswer('text')
  return value
}

/** The JSON of an answer, or `{}` when it is not JSON; `MalformedAnswer` when `isChecked` and a name or a text of it holds a lone surrogate. */
export function parseAnswer(text: string, isChecked: boolean): unknown {
  try {
    return JSON.parse(text, isChecked ? refuseLoneSurrogates : undefined)
  } catch (error) {
    if (error instanceof MalformedAnswer) throw error
    return {}
  }
}
