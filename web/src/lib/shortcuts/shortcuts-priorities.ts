let priority = 1;
const next = () => priority++;

export const shortcutsPriorities = {
  // modals/forms (highest priority — handled first)
  collectionForm: next(),
  textEditor: next(),
  // page components
  collectionPage: next(),
  studyPage: next(),
  // root layout (lowest priority)
  root: next(),
} as const;
