import { t } from "./i18n";

export type Language = "en" | "es";
export type Brand = "apple" | "beats" | "xiaomi" | "gamesir" | "other";
export type ShapeFamily = "stem" | "bean" | "headphones" | "gamepad";
export type BatterySource = "none" | "apple" | "fast_pair" | "xiaomi" | "gamesir" | "windows";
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
  charging: boolean;
}

/** Known battery values of a headset, in display order. */
export function batteryItems(h: HeadsetState): BatteryItem[] {
  if (h.single !== null) {
    const { single: level, singleCharging: charging } = h;
    return [{ key: "single", label: t.battery.single, short: "", level, charging }];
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
