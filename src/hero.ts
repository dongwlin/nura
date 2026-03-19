import { heroui } from "@heroui/react";

const lightDefault = {
  50: "#fafafa",
  100: "#f4f4f5",
  200: "#e4e4e7",
  300: "#d4d4d8",
  400: "#a1a1aa",
  500: "#71717a",
  600: "#52525b",
  700: "#3f3f46",
  800: "#27272a",
  900: "#18181b",
  DEFAULT: "#71717a",
  foreground: "#ffffff",
};

const darkDefault = {
  50: "#f8fafc",
  100: "#e2e8f0",
  200: "#cbd5e1",
  300: "#94a3b8",
  400: "#64748b",
  500: "#475569",
  600: "#334155",
  700: "#1e293b",
  800: "#0f172a",
  900: "#020617",
  DEFAULT: "#94a3b8",
  foreground: "#0f172a",
};

const lightPrimary = {
  50: "#eff6ff",
  100: "#dbeafe",
  200: "#bfdbfe",
  300: "#93c5fd",
  400: "#60a5fa",
  500: "#3b82f6",
  600: "#2563eb",
  700: "#1d4ed8",
  800: "#1e40af",
  900: "#1e3a8a",
  DEFAULT: "#2563eb",
  foreground: "#ffffff",
};

const darkPrimary = {
  50: "#eff6ff",
  100: "#dbeafe",
  200: "#bfdbfe",
  300: "#93c5fd",
  400: "#60a5fa",
  500: "#3b82f6",
  600: "#2563eb",
  700: "#1d4ed8",
  800: "#1e40af",
  900: "#1e3a8a",
  DEFAULT: "#60a5fa",
  foreground: "#081120",
};

const lightSecondary = {
  50: "#f5f3ff",
  100: "#ede9fe",
  200: "#ddd6fe",
  300: "#c4b5fd",
  400: "#a78bfa",
  500: "#8b5cf6",
  600: "#7c3aed",
  700: "#6d28d9",
  800: "#5b21b6",
  900: "#4c1d95",
  DEFAULT: "#7c3aed",
  foreground: "#ffffff",
};

const darkSecondary = {
  50: "#faf5ff",
  100: "#f3e8ff",
  200: "#e9d5ff",
  300: "#d8b4fe",
  400: "#c084fc",
  500: "#a855f7",
  600: "#9333ea",
  700: "#7e22ce",
  800: "#6b21a8",
  900: "#581c87",
  DEFAULT: "#c4b5fd",
  foreground: "#241046",
};

const successScale = {
  50: "#f0fdf4",
  100: "#dcfce7",
  200: "#bbf7d0",
  300: "#86efac",
  400: "#4ade80",
  500: "#22c55e",
  600: "#16a34a",
  700: "#15803d",
  800: "#166534",
  900: "#14532d",
  DEFAULT: "#16a34a",
  foreground: "#ffffff",
};

const warningScale = {
  50: "#fffbeb",
  100: "#fef3c7",
  200: "#fde68a",
  300: "#fcd34d",
  400: "#fbbf24",
  500: "#f59e0b",
  600: "#d97706",
  700: "#b45309",
  800: "#92400e",
  900: "#78350f",
  DEFAULT: "#f59e0b",
  foreground: "#1f2937",
};

const dangerScale = {
  50: "#fef2f2",
  100: "#fee2e2",
  200: "#fecaca",
  300: "#fca5a5",
  400: "#f87171",
  500: "#ef4444",
  600: "#dc2626",
  700: "#b91c1c",
  800: "#991b1b",
  900: "#7f1d1d",
  DEFAULT: "#dc2626",
  foreground: "#ffffff",
};

export default heroui({
  defaultTheme: "light",
  defaultExtendTheme: "light",
  layout: {
    radius: {
      small: "0.75rem",
      medium: "1rem",
      large: "1.25rem",
    },
    borderWidth: {
      small: "1px",
      medium: "1px",
      large: "2px",
    },
    boxShadow: {
      small: "0 8px 24px rgb(15 23 42 / 0.06)",
      medium: "0 16px 40px rgb(15 23 42 / 0.08)",
      large: "0 24px 64px rgb(15 23 42 / 0.12)",
    },
    fontSize: {
      tiny: "0.75rem",
      small: "0.875rem",
      medium: "1rem",
      large: "1.125rem",
    },
    lineHeight: {
      tiny: "1rem",
      small: "1.25rem",
      medium: "1.5rem",
      large: "1.75rem",
    },
    hoverOpacity: 0.92,
    disabledOpacity: 0.55,
  },
  themes: {
    light: {
      colors: {
        background: "#f4f7fb",
        foreground: "#111827",
        divider: "#e5e7eb",
        overlay: "#111827",
        focus: "#2563eb",
        content1: "#ffffff",
        content2: "#f8fafc",
        content3: "#eef2ff",
        content4: "#e2e8f0",
        default: lightDefault,
        primary: lightPrimary,
        secondary: lightSecondary,
        success: successScale,
        warning: warningScale,
        danger: dangerScale,
      },
    },
    dark: {
      extend: "dark",
      colors: {
        background: "#0a0f1a",
        foreground: "#f8fafc",
        divider: "#1e293b",
        overlay: "#020617",
        focus: "#60a5fa",
        content1: "#101826",
        content2: "#0f172a",
        content3: "#172033",
        content4: "#1e293b",
        default: darkDefault,
        primary: darkPrimary,
        secondary: darkSecondary,
        success: {
          ...successScale,
          DEFAULT: "#4ade80",
          foreground: "#052e16",
        },
        warning: {
          ...warningScale,
          DEFAULT: "#fbbf24",
          foreground: "#422006",
        },
        danger: {
          ...dangerScale,
          DEFAULT: "#f87171",
          foreground: "#450a0a",
        },
      },
    },
  },
});
