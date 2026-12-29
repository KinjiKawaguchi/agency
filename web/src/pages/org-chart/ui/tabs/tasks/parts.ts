import { onDemand } from '@/shared/lib/loading'

// The parts of the tasks tab that its list does not wait for: what stands over the list comes after it, and the rest when it is opened.
export const tools = onDemand(() => import('./TasksTools'))
export const taskDetail = onDemand(() => import('./TaskDetail'))
export const projectDetail = onDemand(() => import('./ProjectDetail'))
export const taskBoard = onDemand(() => import('./TaskBoard'))
export const taskPeriods = onDemand(() => import('./TaskPeriods'))
export const projectsProgress = onDemand(() => import('./progress/ProjectsProgress'))

/** Every part at once, for a test that draws the tab as it stands once its files are here. */
export const loadTaskParts = () => Promise.all([tools, taskDetail, projectDetail, taskBoard, taskPeriods, projectsProgress].map((part) => part.load()))
