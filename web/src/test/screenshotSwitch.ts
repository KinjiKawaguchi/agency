/**
 * Whether the end-to-end tests keep their screenshots: yes, unless the run says `E2E_SCREENSHOTS=0`. The screenshots are pictures for people to look at
 * (the `web-screenshots` artifact of CI); no assertion reads them, so a run that nobody will look at leaves them out and the tests still decide.
 */
export function keepsScreenshots(environment: Readonly<Record<string, string | undefined>>): boolean {
  return environment.E2E_SCREENSHOTS !== '0'
}
