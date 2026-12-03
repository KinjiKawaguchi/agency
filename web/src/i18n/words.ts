/**
 * The English words of the whole catalog, area by area. Each file of `en/` adds the areas it writes to this interface from where they are written (`declare module '../words'`), so that
 * no shared list names them: a new area is its own files (`en/<area>.ts`, `ja/<area>.ts`, `areas/<area>.ts`) and nothing that another new area also edits.
 */
export interface EnglishWords {}
