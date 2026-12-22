import React from "react";
import * as stylex from "@stylexjs/stylex";
import { MoreOptionsMenu } from "./MotionPrimitives";
import { astryxTokens } from "./tokens.stylex";

const styles = stylex.create({
  bar: {
    display: "flex",
    flexWrap: "wrap",
    alignItems: "center",
    justifyContent: "space-between",
    gap: astryxTokens.sp3,
  },
  primaryRow: {
    display: "flex",
    flexWrap: "wrap",
    alignItems: "center",
    gap: astryxTokens.sp2,
  },
});

export function ToolbarWithDisclosure({
  primaryActions,
  secondaryActions,
  moreLabel = "More options",
}: {
  primaryActions: React.ReactNode[];
  secondaryActions?: React.ReactNode;
  moreLabel?: string;
}): React.ReactElement {
  // Enforce Rule 124 Hick cap cleanly on flat primary items.
  const visiblePrimary = primaryActions.slice(0, 6);
  const overflowItems = primaryActions.slice(6);

  return (
    <div {...stylex.props(styles.bar)}>
      <div {...stylex.props(styles.primaryRow)}>{visiblePrimary}</div>
      {(secondaryActions || overflowItems.length > 0) ? (
        <MoreOptionsMenu label={moreLabel}>
          <div {...stylex.props(styles.primaryRow)}>
            {overflowItems}
            {secondaryActions}
          </div>
        </MoreOptionsMenu>
      ) : null}
    </div>
  );
}
