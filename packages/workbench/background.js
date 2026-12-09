// Applies and removes the background blur on each web document. Existing stylesheets are not changed.
// SCRIM_BLUR is the chrome metric scrim-blur, declared before this script when the frontend is staged (backgroundScript).
(() => {
  const sheet = new CSSStyleSheet();
  sheet.replaceSync(`:root { filter: blur(${SCRIM_BLUR}) !important }`);
  let enabled = window.__soksakBackground === true;
  Object.defineProperty(window, "__soksakBackground", {
    get: () => enabled,
    set(value) {
      enabled = value === true;
      const rest = document.adoptedStyleSheets.filter((item) => item !== sheet);
      document.adoptedStyleSheets = enabled ? [...rest, sheet] : rest;
    },
  });
  window.__soksakBackground = enabled;
})();
