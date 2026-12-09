import type { TextSelection } from "@/playground/caret";

/** Time window (ms) within which contiguous same-kind edits coalesce into one undo step. */
export const COALESCE_MS = 600;
/** Maximum snapshots retained in the undo stack. */
export const MAX_HISTORY = 200;

export type EditKind = "insert" | "delete" | "other";

export interface EditSnapshot {
  readonly code: string;
  readonly selection: TextSelection;
}

export interface EditRecord {
  readonly beforeSelection: TextSelection;
  readonly nextCode: string;
  readonly nextSelection: TextSelection;
  readonly kind: EditKind;
  readonly changedText: string;
  readonly now: number;
}

export interface EditHistory {
  readonly record: (entry: EditRecord) => void;
  readonly undo: () => EditSnapshot | null;
  readonly redo: () => EditSnapshot | null;
  readonly reset: (snapshot: EditSnapshot) => void;
  readonly canUndo: () => boolean;
  readonly canRedo: () => boolean;
}

type CharClass = "word" | "space" | "newline" | "punct";

function classifyChar(ch: string): CharClass {
  if (ch === "\n") {
    return "newline";
  }
  if (/\s/.test(ch)) {
    return "space";
  }
  if (/\w/.test(ch)) {
    return "word";
  }
  return "punct";
}

function sameSelection(a: TextSelection, b: TextSelection): boolean {
  return a.start === b.start && a.end === b.end;
}

/**
 * Computes the single inserted or deleted slice between two versions of `code` when possible,
 * so word/punctuation boundaries can break undo groups even without `beforeinput` metadata.
 */
export interface InferredEdit {
  readonly kind: EditKind;
  readonly changedText: string;
}

export function inferEdit(prev: string, next: string): InferredEdit {
  if (next.length > prev.length) {
    let prefix = 0;
    while (prefix < prev.length && prev.charCodeAt(prefix) === next.charCodeAt(prefix)) {
      prefix += 1;
    }
    let suffix = 0;
    while (
      suffix < prev.length - prefix &&
      prev.charCodeAt(prev.length - 1 - suffix) === next.charCodeAt(next.length - 1 - suffix)
    ) {
      suffix += 1;
    }
    const changed = next.slice(prefix, next.length - suffix);
    const kind: EditKind = changed.length === 1 ? "insert" : "other";
    return { kind, changedText: changed };
  }
  if (next.length < prev.length) {
    let prefix = 0;
    while (prefix < next.length && prev.charCodeAt(prefix) === next.charCodeAt(prefix)) {
      prefix += 1;
    }
    let suffix = 0;
    while (
      suffix < next.length - prefix &&
      prev.charCodeAt(prev.length - 1 - suffix) === next.charCodeAt(next.length - 1 - suffix)
    ) {
      suffix += 1;
    }
    const changed = prev.slice(prefix, prev.length - suffix);
    const kind: EditKind = changed.length === 1 ? "delete" : "other";
    return { kind, changedText: changed };
  }
  return { kind: "other", changedText: "" };
}

/**
 * VS Code-style undo/redo history for the Playground editor.
 *
 * Groups contiguous single-character inserts and deletes within `COALESCE_MS` by word/token
 * class, breaking cleanly on whitespace transitions, newlines, pauses, pastes, and caret jumps.
 */
export function createEditHistory(initial: EditSnapshot): EditHistory {
  let current: EditSnapshot = initial;
  const undoStack: Array<EditSnapshot> = [];
  const redoStack: Array<EditSnapshot> = [];

  let groupKind: EditKind = "other";
  let groupClass: CharClass | null = null;
  let lastAt = -Infinity;
  let lastCaret = -1;

  const clearGrouping = () => {
    groupKind = "other";
    groupClass = null;
    lastAt = -Infinity;
    lastCaret = -1;
  };

  const canCoalesce = (entry: EditRecord, nextClass: CharClass): boolean => {
    if (undoStack.length === 0 || entry.kind === "other" || entry.kind !== groupKind) {
      return false;
    }
    if (entry.changedText.length !== 1 || nextClass === "newline") {
      return false;
    }
    if (entry.now - lastAt > COALESCE_MS) {
      return false;
    }
    if (entry.beforeSelection.start !== entry.beforeSelection.end) {
      return false;
    }
    if (entry.beforeSelection.start !== lastCaret) {
      return false;
    }
    if (groupClass === null) {
      return true;
    }
    if (entry.kind === "insert") {
      // Allow trailing space to attach to the word typed, but start a new group after space.
      if (groupClass === "word" && nextClass === "space") {
        return true;
      }
      return groupClass === nextClass;
    }
    // Contiguous deletes coalesce within the same character class.
    return groupClass === nextClass;
  };

  const record = (entry: EditRecord) => {
    if (entry.nextCode === current.code && sameSelection(entry.nextSelection, current.selection)) {
      return;
    }
    const nextClass = entry.changedText.length === 1 ? classifyChar(entry.changedText) : "newline";
    if (!canCoalesce(entry, nextClass)) {
      undoStack.push({ code: current.code, selection: entry.beforeSelection });
      if (undoStack.length > MAX_HISTORY) {
        undoStack.shift();
      }
    }
    redoStack.length = 0;
    current = { code: entry.nextCode, selection: entry.nextSelection };
    groupKind = entry.kind;
    groupClass = entry.kind === "other" ? null : nextClass;
    lastAt = entry.now;
    lastCaret = entry.nextSelection.start;
  };

  const undo = (): EditSnapshot | null => {
    const prev = undoStack.pop();
    if (!prev) {
      return null;
    }
    redoStack.push(current);
    current = prev;
    clearGrouping();
    return prev;
  };

  const redo = (): EditSnapshot | null => {
    const next = redoStack.pop();
    if (!next) {
      return null;
    }
    undoStack.push(current);
    current = next;
    clearGrouping();
    return next;
  };

  const reset = (snapshot: EditSnapshot) => {
    current = snapshot;
    undoStack.length = 0;
    redoStack.length = 0;
    clearGrouping();
  };

  return {
    record,
    undo,
    redo,
    reset,
    canUndo: () => undoStack.length > 0,
    canRedo: () => redoStack.length > 0,
  };
}
