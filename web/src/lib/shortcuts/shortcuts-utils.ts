export const getKeysCombo = (event: KeyboardEvent): string => {
  const { key, ctrlKey, metaKey, altKey, shiftKey } = event;
  let combo = "";
  if (ctrlKey) combo += "ctrl+";
  if (metaKey) combo += "cmd+";
  if (altKey) combo += "alt+";
  if (shiftKey) combo += "shift+";
  combo += key;

  if (combo === "shift+:") return ":";
  if (combo === "Escape" || combo === "cmd+j") return "Escape";
  return combo;
};
