export type VtKeyInput = Pick<KeyboardEvent, "key" | "ctrlKey" | "altKey" | "metaKey" | "shiftKey">;

export function keyEventToVt(ev: VtKeyInput): string | null {
  if (ev.metaKey) {
    return null;
  }
  if (ev.ctrlKey && !ev.altKey && ev.key.length === 1) {
    const code = ev.key.toUpperCase().charCodeAt(0);
    if (code >= 64 && code <= 95) {
      return String.fromCharCode(code - 64);
    }
  }
  switch (ev.key) {
    case "Enter":
      return "\r";
    case "Backspace":
      return "\u007f";
    case "Tab":
      return ev.shiftKey ? "\u001b[Z" : "\t";
    case "Escape":
      return "\u001b";
    case "ArrowUp":
      return "\u001b[A";
    case "ArrowDown":
      return "\u001b[B";
    case "ArrowRight":
      return "\u001b[C";
    case "ArrowLeft":
      return "\u001b[D";
    case "Home":
      return "\u001b[H";
    case "End":
      return "\u001b[F";
    case "Delete":
      return "\u001b[3~";
    case "PageUp":
      return "\u001b[5~";
    case "PageDown":
      return "\u001b[6~";
    default:
      if (ev.key.length === 1 && !ev.ctrlKey && !ev.altKey) {
        return ev.key;
      }
      return null;
  }
}
