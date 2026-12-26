// UN-UIT web parts 1.0.0 | MIT License, Copyright (c) 2026 usagi / USAGI.NETWORK (see LICENSE)
// Choose, remember and follow the page's colour theme. Load it as a plain script in <head>,
// before the style sheets paint, and call it at once: a module would show the wrong theme first.
//
//   const look = unAppearance({
//     key: "example.appearance", attribute: "data-theme",
//     dark: "night", light: "day", more: ["dusk"],
//   });
//   look.choice           "system", a theme, or null when the saved value is not understood
//   look.theme            the theme on the page now
//   look.set("day")       true when saved, false when only this visit follows it
//   look.watch(update)    calls update(look) now and after each change
//   look.keepEditing      a mousedown listener that leaves the caret in the field being edited
//
// A saved value that is unknown or cannot be read is left alone. The page then follows the
// system, or shows `unreadable` when given. `replace: true` lets a later choice overwrite it.
function unAppearance({ key, attribute, dark, light, more = [], unreadable = "system", replace = false }) {
  const choices = ["system", dark, light, ...more];
  const media = typeof matchMedia === "function"
    ? ["dark", "light"].map(scheme => matchMedia(`(prefers-color-scheme: ${scheme})`)) : [];
  const watchers = [];
  let daily = dark, writable = false, shown;
  const look = {
    choice: null,
    theme: undefined,
    set(choice) {
      if (!choices.includes(choice)) throw new RangeError(`Unknown theme: ${choice}`);
      look.choice = shown = choice;
      show(true);
      if (!writable) return false;
      try {
        localStorage.setItem(key, choice);
        return true;
      } catch {
        return false;
      }
    },
    watch(update) {
      watchers.push(update);
      update(look);
    },
    keepEditing(event) {
      const active = document.activeElement;
      if (event.button === 0 && active && (active.matches("input, textarea") || active.isContentEditable)) event.preventDefault();
    },
  };
  function show(chosen) {
    let theme = shown;
    if (theme === "system") {
      // Both or neither matching says nothing: keep the last day or night theme.
      const [night, day] = media.map(query => query.matches);
      theme = night === day ? daily : night ? dark : light;
    }
    if (theme === dark || theme === light) daily = theme;
    if (look.theme !== theme) document.documentElement.setAttribute(attribute, look.theme = theme);
    else if (!chosen) return;
    for (const update of watchers) update(look);
  }
  try {
    const saved = localStorage.getItem(key);
    const known = saved === null || choices.includes(saved);
    if (known) look.choice = saved ?? "system";
    writable = known || replace;
  } catch {
    // Storage is blocked: this visit only.
  }
  shown = look.choice ?? unreadable;
  show();
  for (const query of media) query.addEventListener("change", () => { if (shown === "system") show(); });
  return look;
}
