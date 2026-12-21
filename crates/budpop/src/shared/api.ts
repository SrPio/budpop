import { invoke } from "@tauri-apps/api/core";
import type {
  EngineStatus,
  HeadsetState,
  PopupMode,
  PopupPayload,
  Settings,
  ShapeFamily,
} from "./types";

export const api = {
  getSettings: () => invoke<Settings>("get_settings"),
  saveSettings: (settings: Settings) => invoke<Settings>("save_settings", { settings }),
  getHeadsets: () => invoke<HeadsetState[]>("get_headsets"),
  getStatus: () => invoke<EngineStatus>("get_status"),
  showTestPopup: (mode?: PopupMode, family?: ShapeFamily) =>
    invoke<void>("show_test_popup", { mode, family }),
  showHeadsetPopup: (id: string) => invoke<void>("show_headset_popup", { id }),
  hidePopup: () => invoke<void>("hide_popup"),
  takePendingPopup: () => invoke<PopupPayload | null>("take_pending_popup"),
  openDashboard: () => invoke<void>("open_dashboard"),
  showFlyout: (height: number) => invoke<void>("show_flyout", { height }),
  hideFlyout: () => invoke<void>("hide_flyout"),
  startCapture: (seconds: number) => invoke<string>("start_capture", { seconds }),
  captureNote: (text: string) => invoke<void>("capture_note", { text }),
  openCapturesFolder: () => invoke<void>("open_captures_folder"),
};

export const EVENTS = {
  popupShow: "popup:show",
  flyoutOpen: "flyout:open",
  headsetUpdated: "headset-updated",
  headsetRemoved: "headset-removed",
  status: "engine-status",
  captureFinished: "capture-finished",
} as const;
