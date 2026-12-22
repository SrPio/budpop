import { invoke } from "@tauri-apps/api/core";
import type {
  EngineStatus,
  HeadsetState,
  Language,
  PopupMode,
  PopupPayload,
  Settings,
  ShapeFamily,
} from "./types";

export const api = {
  getLanguage: () => invoke<Language>("get_language"),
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
  startCapture: (seconds: number) => invoke<string>("start_capture", { seconds }),
  captureNote: (text: string) => invoke<void>("capture_note", { text }),
  openCapturesFolder: () => invoke<void>("open_captures_folder"),
};

export const EVENTS = {
  popupShow: "popup:show",
  headsetUpdated: "headset-updated",
  headsetRemoved: "headset-removed",
  status: "engine-status",
  captureFinished: "capture-finished",
} as const;
