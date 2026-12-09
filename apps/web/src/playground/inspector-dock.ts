import { DEFAULT_LAYOUT, INSPECTOR_MAX_WIDTH, INSPECTOR_MIN_WIDTH } from "@/playground/persistence";

export const INSPECTOR_MIN_PX = INSPECTOR_MIN_WIDTH;
export const INSPECTOR_MAX_PX = INSPECTOR_MAX_WIDTH;
/** The largest share of the playground body the inspector may take. */
export const INSPECTOR_MAX_SHARE = 0.55;
/** Below this playground width the inspector is a drawer over the code, as in `stage.css`. */
export const COMPACT_MAX_PX = 680;
const STEP_PX = 16;
const SHIFT_STEP_PX = 48;

/**
 * The widest the inspector may be beside a body this wide.
 * An unmeasured body, passed as infinity, allows the full maximum.
 */
export function inspectorMaxWidth(bodyWidth: number): number {
  const share = Math.floor(bodyWidth * INSPECTOR_MAX_SHARE);
  return Math.max(INSPECTOR_MIN_PX, Math.min(INSPECTOR_MAX_PX, share));
}

export function clampInspectorWidth(width: number, bodyWidth: number): number {
  return Math.round(Math.min(inspectorMaxWidth(bodyWidth), Math.max(INSPECTOR_MIN_PX, width)));
}

/**
 * Computes the inspector width for a splitter key press, or null for ignored keys.
 *
 * The arrows move the splitter, so ArrowLeft widens the inspector.
 * Home and End jump to the narrowest and widest widths, and Enter restores the default.
 */
export function widthForKey(
  key: string,
  shiftKey: boolean,
  width: number,
  bodyWidth: number,
): number | null {
  const step = shiftKey ? SHIFT_STEP_PX : STEP_PX;
  switch (key) {
    case "ArrowLeft":
      return clampInspectorWidth(width + step, bodyWidth);
    case "ArrowRight":
      return clampInspectorWidth(width - step, bodyWidth);
    case "Home":
      return INSPECTOR_MIN_PX;
    case "End":
      return inspectorMaxWidth(bodyWidth);
    case "Enter":
      return clampInspectorWidth(DEFAULT_LAYOUT.inspectorWidth, bodyWidth);
    default:
      return null;
  }
}
