import { useEffect, useState } from "react";

type SystemTheme = "light" | "dark";

function getSystemTheme(): SystemTheme {
  if (typeof window === "undefined" || typeof window.matchMedia !== "function") {
    return "light";
  }

  return window.matchMedia("(prefers-color-scheme: dark)").matches ? "dark" : "light";
}

export function useSystemTheme() {
  const [theme, setTheme] = useState<SystemTheme>(() => getSystemTheme());

  useEffect(() => {
    const mediaQuery = window.matchMedia("(prefers-color-scheme: dark)");

    const syncTheme = () => {
      const nextTheme = mediaQuery.matches ? "dark" : "light";

      document.documentElement.classList.remove("light", "dark");
      document.documentElement.classList.add(nextTheme);
      document.documentElement.dataset.theme = nextTheme;

      setTheme(nextTheme);
    };

    syncTheme();

    if (typeof mediaQuery.addEventListener === "function") {
      mediaQuery.addEventListener("change", syncTheme);
      return () => {
        mediaQuery.removeEventListener("change", syncTheme);
      };
    }

    mediaQuery.addListener(syncTheme);
    return () => {
      mediaQuery.removeListener(syncTheme);
    };
  }, []);

  return theme;
}
