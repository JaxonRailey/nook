/** Accent colors offered in the settings. Their values are in app.css. */
export const ACCENTS = ["violet", "blue", "teal", "green", "amber", "orange", "pink", "graphite"] as const;

export type Accent = (typeof ACCENTS)[number];
