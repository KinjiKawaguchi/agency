/**
 * Joins classes for the sidebar. Every page draws it before anything else, so it brings no library with it: Base UI's useRender and the cn package would be a tenth of the first script.
 * Classes are joined as they are. Two that set the same thing do not replace each other here, so give a part only classes for what it leaves open.
 */
export const cn = (...classes: (string | undefined)[]): string => classes.filter(Boolean).join(" ")
