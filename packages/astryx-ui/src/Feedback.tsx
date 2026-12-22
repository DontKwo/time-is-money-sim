import React from "react";
import * as stylex from "@stylexjs/stylex";
import { MaskRevealDialog } from "./MotionPrimitives";
import { astryxTokens } from "./tokens.stylex";

const styles = stylex.create({
  banner: {
    margin: 0,
    padding: astryxTokens.padBanner,
    borderRadius: astryxTokens.radius,
    backgroundColor: astryxTokens.surfaceAlt,
    color: astryxTokens.text,
    fontSize: astryxTokens.textBase,
    borderWidth: astryxTokens.borderW,
    borderStyle: "solid",
    borderColor: astryxTokens.border,
    userSelect: "text",
  },
  bannerError: {
    borderColor: astryxTokens.danger,
    color: astryxTokens.danger,
  },
  emptyBox: {
    padding: astryxTokens.sp6,
    textAlign: "center",
    color: astryxTokens.muted,
    borderWidth: astryxTokens.borderW,
    borderStyle: "dashed",
    borderColor: astryxTokens.border,
    borderRadius: astryxTokens.radius,
    userSelect: "text",
  },
  emptyTitle: {
    margin: 0,
    marginBottom: astryxTokens.sp1,
    fontWeight: 600,
  },
  emptyHint: {
    margin: 0,
    marginBottom: astryxTokens.sp3,
    fontSize: astryxTokens.textSm,
  },
  dialogActions: {
    display: "flex",
    justifyContent: "flex-end",
    gap: astryxTokens.sp2,
    marginTop: astryxTokens.sp4,
  },
});

export function ErrorBanner({
  message,
  isError = false,
  id,
}: {
  message: string;
  isError?: boolean;
  id?: string;
}): React.ReactElement {
  const sx = stylex.props(styles.banner, isError && styles.bannerError);
  const className = [isError ? "error" : "ok", sx.className].filter(Boolean).join(" ");
  return (
    <p
      id={id}
      role="status"
      aria-live="polite"
      data-error={isError ? "true" : "false"}
      style={sx.style}
      className={className}
    >
      {message}
    </p>
  );
}

export function EmptyState({
  title,
  hint,
  action,
}: {
  title: string;
  hint?: string;
  action?: React.ReactNode;
}): React.ReactElement {
  return (
    <div {...stylex.props(styles.emptyBox)}>
      <p {...stylex.props(styles.emptyTitle)}>{title}</p>
      {hint ? (
        <p className="ui-selectable-text" style={{ marginBottom: astryxTokens.sp3, fontSize: astryxTokens.textSm }}>
          {hint}
        </p>
      ) : null}
      {action}
    </div>
  );
}

export function ConfirmDialog({
  open,
  title,
  message,
  confirmLabel = "Confirm",
  onConfirm,
  onCancel,
}: {
  open: boolean;
  title: string;
  message: string;
  confirmLabel?: string;
  onConfirm: () => void;
  onCancel: () => void;
}): React.ReactElement | null {
  return (
    <MaskRevealDialog open={open} title={title} onClose={onCancel}>
      <p className="ui-selectable-text" style={{ margin: 0 }}>
        {message}
      </p>
      <div {...stylex.props(styles.dialogActions)}>
        <button type="button" data-testid="confirm.cancel" onClick={onCancel}>
          Cancel
        </button>
        <button type="button" data-testid="confirm.accept" className="ui-btn-primary" onClick={onConfirm}>
          {confirmLabel}
        </button>
      </div>
    </MaskRevealDialog>
  );
}
