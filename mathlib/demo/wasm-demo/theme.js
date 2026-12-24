/**
 * Light and dark colors for all demo pages.
 * Load it in the head, so that a dark page never flashes white. It applies the saved theme and
 * puts a button into #theme-toggle-container.
 */
(function () {
  const STORAGE_KEY = "mathlib-demo-theme";
  // The button shows what a click leads to.
  const ICONS = {
    dark: '<circle cx="12" cy="12" r="4"/><path d="M12 2.5V5M12 19v2.5M2.5 12H5M19 12h2.5M5.3 5.3L7 7M17 17l1.7 1.7M5.3 18.7L7 17M17 7l1.7-1.7"/>',
    light: '<path d="M20 14.5A8.5 8.5 0 0 1 9.5 4 8.5 8.5 0 1 0 20 14.5z"/>',
  };

  function getTheme() {
    try {
      const t = localStorage.getItem(STORAGE_KEY);
      return t === "dark" ? "dark" : "light";
    } catch (_) {
      return "light";
    }
  }

  function setTheme(theme) {
    theme = theme === "dark" ? "dark" : "light";
    try {
      localStorage.setItem(STORAGE_KEY, theme);
    } catch (_) {}
    document.documentElement.setAttribute("data-theme", theme);
    return theme;
  }

  function applyTheme() {
    const theme = getTheme();
    document.documentElement.setAttribute("data-theme", theme);
  }

  function renderToggle(container) {
    if (!container) return;
    const btn = document.createElement("button");
    btn.type = "button";
    btn.className = "theme-toggle";
    btn.setAttribute("aria-label", "Toggle dark mode");
    const draw = function (theme) {
      btn.innerHTML = '<svg class="icon" viewBox="0 0 24 24" aria-hidden="true">' + ICONS[theme] + "</svg>";
      btn.title = theme === "dark" ? "Light colors" : "Dark colors";
    };
    draw(getTheme());
    btn.addEventListener("click", function () {
      draw(setTheme(getTheme() === "dark" ? "light" : "dark"));
    });
    container.appendChild(btn);
  }

  applyTheme();
  if (document.readyState === "loading") {
    document.addEventListener("DOMContentLoaded", function () {
      renderToggle(document.getElementById("theme-toggle-container"));
    });
  } else {
    renderToggle(document.getElementById("theme-toggle-container"));
  }

  window.mathlibDemoTheme = { getTheme: getTheme, setTheme: setTheme };
})();
