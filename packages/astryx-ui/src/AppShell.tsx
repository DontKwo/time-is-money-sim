import React from "react";
import * as stylex from "@stylexjs/stylex";
import { astryxTokens } from "./tokens.stylex";

const styles = stylex.create({
  root: {
    maxWidth: astryxTokens.maxShell,
    width: "100%",
    marginInline: "auto",
    padding: astryxTokens.padShell,
    display: "flex",
    flexDirection: "column",
    gap: astryxTokens.sp3,
    overflowX: "hidden",
  },
  header: {
    display: "flex",
    flexWrap: "wrap",
    alignItems: "center",
    justifyContent: "space-between",
    gap: astryxTokens.sp3,
    paddingBottom: astryxTokens.sp3,
    borderBottomWidth: astryxTokens.borderW,
    borderBottomStyle: "solid",
    borderBottomColor: astryxTokens.border,
    minWidth: 0,
    maxWidth: "100%",
  },
  brandGroup: {
    display: "flex",
    alignItems: "center",
    gap: astryxTokens.sp3,
    flex: astryxTokens.brandFlexBasis,
    minWidth: 0,
    maxWidth: "100%",
  },
  mark: {
    width: astryxTokens.markSize,
    height: astryxTokens.markSize,
    borderRadius: astryxTokens.radius,
    backgroundColor: astryxTokens.accent,
    color: astryxTokens.accentText,
    display: "grid",
    placeItems: "center",
    fontWeight: 700,
    fontSize: astryxTokens.textBase,
    flexShrink: 0,
  },
  titleWrap: {
    flex: "1 1 0",
    minWidth: 0,
    maxWidth: "100%",
  },
  title: {
    margin: 0,
    fontSize: astryxTokens.textLg,
    fontWeight: 600,
    letterSpacing: "-0.01em",
    overflowWrap: "anywhere",
  },
  subtitle: {
    margin: 0,
    marginTop: astryxTokens.sp1,
    fontSize: astryxTokens.textSm,
    color: astryxTokens.muted,
    userSelect: "text",
    overflowWrap: "anywhere",
  },
  actions: {
    display: "flex",
    alignItems: "center",
    flexWrap: "wrap",
    gap: astryxTokens.sp2,
    maxWidth: "100%",
  },
  main: {
    display: "flex",
    flexDirection: "column",
    gap: astryxTokens.sp3,
    minWidth: 0,
    maxWidth: "100%",
  },
});

export function AppShell({
  markText,
  title,
  subtitle,
  headerActions,
  children,
}: {
  markText: string;
  title: string;
  subtitle?: string;
  headerActions?: React.ReactNode;
  children: React.ReactNode;
}): React.ReactElement {
  return (
    <div {...stylex.props(styles.root)}>
      <header {...stylex.props(styles.header)}>
        <div {...stylex.props(styles.brandGroup)}>
          <div {...stylex.props(styles.mark)} aria-hidden="true">
            {markText}
          </div>
          <div {...stylex.props(styles.titleWrap)}>
            <h1 {...stylex.props(styles.title)}>{title}</h1>
            {subtitle ? <p {...stylex.props(styles.subtitle)}>{subtitle}</p> : null}
          </div>
        </div>
        {headerActions ? <div {...stylex.props(styles.actions)}>{headerActions}</div> : null}
      </header>
      <main {...stylex.props(styles.main)}>{children}</main>
    </div>
  );
}
