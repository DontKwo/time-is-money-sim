import React from "react";
import { IconCrossfade } from "./MotionPrimitives";

function SunGlyph(): React.ReactElement {
  return (
    <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" aria-hidden="true">
      <circle cx="12" cy="12" r="4" />
      <path d="M12 2v2M12 20v2M4.93 4.93l1.41 1.41M17.66 17.66l1.41 1.41M2 12h2M20 12h2M4.93 19.07l1.41-1.41M17.66 6.34l1.41-1.41" />
    </svg>
  );
}

function MoonGlyph(): React.ReactElement {
  return (
    <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" aria-hidden="true">
      <path d="M21 12.79A9 9 0 1 1 11.21 3 7 7 0 0 0 21 12.79z" />
    </svg>
  );
}

export function ThemeToggle({
  theme,
  onToggle,
  testId,
}: {
  theme: "light" | "dark";
  onToggle: () => void;
  testId?: string;
}): React.ReactElement {
  return (
    <button
      type="button"
      id={testId}
      data-testid="main.toggle_theme"
      data-frequency="frequent"
      aria-label="Toggle light or dark theme"
      onClick={onToggle}
    >
      <IconCrossfade
        active={theme === "dark"}
        whenActive={<SunGlyph />}
        whenIdle={<MoonGlyph />}
        label={theme === "dark" ? "Switch to light theme" : "Switch to dark theme"}
      />
      <span>{theme === "dark" ? "Light theme" : "Dark theme"}</span>
    </button>
  );
}
