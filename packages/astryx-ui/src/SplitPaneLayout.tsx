import React from "react";
import * as stylex from "@stylexjs/stylex";
import { astryxTokens } from "./tokens.stylex";

const styles = stylex.create({
  grid: {
    display: "grid",
    gridTemplateColumns: {
      default: "minmax(0, 1.35fr) minmax(18.75rem, 0.95fr)",
      "@media (max-width: 56.25rem)": "minmax(0, 1fr)",
    },
    gap: astryxTokens.sp4,
    alignItems: "start",
    minWidth: 0,
    maxWidth: "100%",
  },
  pane: {
    minWidth: 0,
    maxWidth: "100%",
    backgroundColor: astryxTokens.surface,
    borderWidth: astryxTokens.borderW,
    borderStyle: "solid",
    borderColor: astryxTokens.border,
    borderRadius: astryxTokens.radius,
    padding: astryxTokens.sp4,
  },
});

export function SplitPaneLayout({
  primary,
  secondary,
}: {
  primary: React.ReactNode;
  secondary: React.ReactNode;
}): React.ReactElement {
  return (
    <div {...stylex.props(styles.grid)}>
      <section {...stylex.props(styles.pane)}>{primary}</section>
      <aside {...stylex.props(styles.pane)}>{secondary}</aside>
    </div>
  );
}
