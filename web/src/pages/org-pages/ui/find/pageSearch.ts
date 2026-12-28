/** Whether a text holds the words looked for, whatever their case; no words fit every text. */
export const contains = (text: string, words: string): boolean => text.toLowerCase().includes(words.trim().toLowerCase())
