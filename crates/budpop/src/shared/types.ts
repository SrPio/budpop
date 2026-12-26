import { t } from "./i18n";

export type Language = "en" | "es";
export type Brand = "apple" | "beats" | "xiaomi" | "gamesir" | "playstation" | "xbox" | "other";
export type ShapeFamily = "stem" | "bean" | "headphones" | "gamepad" | "playstation";
export type BatterySource = "none" | "apple" | "fast_pair" | "xiaomi" | "controller" | "windows";
export type PopupMode = "compact" | "large";
export type PopupReason = "connected" | "low_battery" | "preview";

export interface Battery {
  level: number | null;
  charging: boolean;
}

export interface HeadsetState {
  id: string;
  name: string;
  brand: Brand;
  model: string;
  family: ShapeFamily;
  left: Battery;
  right: Battery;
  case: Battery;
  single: number | null;
  /** The single battery is charging; its level may be unknown meanwhile. */
  singleCharging: boolean;
  /** `single` stands for a coarse step: empty, low, medium or full. */
  singleApproximate: boolean;
  leftInEar: boolean | null;
  rightInEar: boolean | null;
  lidOpen: boolean | null;
  source: BatterySource;
  connected: boolean;
}

export interface PopupPayload {
  headset: HeadsetState;
  mode: PopupMode;
  durationMs: number;
  modelColor: string;
  reason: PopupReason;
}

export interface Settings {
  popupMode: PopupMode;
  popupDurationSecs: number;
  showOnConnect: boolean;
  lowBatteryAlert: boolean;
  lowBatteryThreshold: number;
  modelColor: string;
  launchAtLogin: boolean;
  taskbarIndicators: boolean;
  playstationBluetoothBattery: boolean;
}

export interface CaptureStatus {
  path: string;
  records: number;
  remainingSecs: number;
}

export interface EngineStatus {
  scanning: boolean;
  devicesReady: boolean;
  error: string | null;
  capture: CaptureStatus | null;
}

/** One battery reading as shown in the UI. */
export interface BatteryItem {
  key: "left" | "right" | "case" | "single";
  label: string;
  short: string;
  level: number;
  /** Shown instead of the percentage when the level is only a coarse step. */
  step?: string;
  charging: boolean;
}

export function isGamepad(h: HeadsetState): boolean {
  return h.family === "gamepad" || h.family === "playstation";
}

/** Name of the coarse step a level stands for (ranges documented by XInput). */
function batteryStep(level: number): string {
  if (level <= 10) return t.battery.empty;
  if (level <= 40) return t.battery.low;
  if (level <= 70) return t.battery.medium;
  return t.battery.full;
}

/** Known battery values of a headset, in display order. */
export function batteryItems(h: HeadsetState): BatteryItem[] {
  if (h.single !== null) {
    const { single: level, singleCharging: charging } = h;
    const step = h.singleApproximate ? batteryStep(level) : undefined;
    return [{ key: "single", label: t.battery.single, short: "", level, step, charging }];
  }
  const items: BatteryItem[] = [];
  const push = (key: BatteryItem["key"], label: string, short: string, b: Battery) => {
    if (b.level !== null) items.push({ key, label, short, level: b.level, charging: b.charging });
  };
  push("left", t.battery.left, t.battery.leftShort, h.left);
  push("right", t.battery.right, t.battery.rightShort, h.right);
  push("case", t.battery.case, t.battery.case, h.case);
  return items;
}

export function levelTone(level: number): "low" | "mid" | "ok" {
  if (level <= 20) return "low";
  if (level <= 40) return "mid";
  return "ok";
}
