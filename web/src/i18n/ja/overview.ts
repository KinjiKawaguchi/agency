// The sentence that says a team could not be read, wherever that team is shown (`shared/TeamFailed`).
import type { Messages } from '../en'

export const overview: Messages['overview'] = {
  loadFailed: (reason) => `このチームを読み込めませんでした: ${reason}`,
}
