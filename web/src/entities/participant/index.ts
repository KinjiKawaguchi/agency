export { placeRowsOf } from './model/placeRows'
export const loadPlace = () => import('./ui/card/Place').then((module) => ({ default: module.Place }))
export const loadAsks = () => import('./ui/Asks').then((module) => ({ default: module.Asks }))
export { Way } from './ui/Way'
export { WhoCard } from './ui/WhoCard'
export { WhoFace, WhoName, type Who } from './ui/Participant'
export { agentNamed, holderNamed, memberNamed, type Named } from './model/named'
