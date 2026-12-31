import { onDemand } from '@/shared/lib/loading'

/** The fields of the home nodes: loaded once the page is idle, or as their button is pressed, so they are no part of the settings' weight. */
export const addNodeForm = onDemand(async () => (await import('./AddNodeForm')).AddNodeForm)
export const nodeNameForm = onDemand(async () => (await import('./NodeNameForm')).NodeNameForm)

/** Loads them ahead of the press; the press itself says so where they do not come. */
export const warmForms = (): void => {
  for (const form of [addNodeForm, nodeNameForm]) void form.load().catch(() => undefined)
}
