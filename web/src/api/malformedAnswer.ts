/** The answer is not what the route promises. The client turns it into a 503, "could not answer", shown in place. */
export class MalformedAnswer extends Error {
  constructor(what: string) {
    super(`The node’s answer has a bad ${what}.`)
    this.name = 'MalformedAnswer'
  }
}
