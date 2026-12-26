<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, watch } from "vue";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { api, EVENTS } from "../shared/api";
import { t } from "../shared/i18n";
import type { EngineStatus, HeadsetState, PopupMode, Settings, ShapeFamily } from "../shared/types";
import HeadsetCard from "./HeadsetCard.vue";
import CapturePanel from "./CapturePanel.vue";

const SAVE_DELAY_MS = 400;
const COLORS = ["#f4f4f2", "#2b2d31", "#d9e4f0", "#f0d9dc", "#dfe8d5", "#ece4d4"];

const headsets = ref<HeadsetState[]>([]);
const status = ref<EngineStatus | null>(null);
const settings = ref<Settings | null>(null);
const saveError = ref<string | null>(null);
const lastCapture = ref<string | null>(null);
const unlisten: UnlistenFn[] = [];
let saveTimer: number | undefined;
let loaded = false;

const statusText = computed(() => {
  if (!status.value) return t.status.starting;
  if (status.value.error) return status.value.error;
  return status.value.scanning ? t.status.listening : t.status.bluetoothOff;
});
const statusOk = computed(() => !!status.value?.scanning && !status.value?.error);

function upsert(state: HeadsetState) {
  const i = headsets.value.findIndex((h) => h.id === state.id);
  if (i >= 0) headsets.value[i] = state;
  else headsets.value.push(state);
}

watch(
  settings,
  (value) => {
    if (!value || !loaded) return;
    clearTimeout(saveTimer);
    saveTimer = window.setTimeout(async () => {
      try {
        saveError.value = null;
        await api.saveSettings(value);
      } catch (e) {
        saveError.value = String(e);
      }
    }, SAVE_DELAY_MS);
  },
  { deep: true },
);

function setMode(mode: PopupMode) {
  if (settings.value) settings.value.popupMode = mode;
}

function preview(family: ShapeFamily) {
  api.showTestPopup(settings.value?.popupMode, family);
}

onMounted(async () => {
  unlisten.push(await listen<HeadsetState>(EVENTS.headsetUpdated, (e) => upsert(e.payload)));
  unlisten.push(
    await listen<string>(EVENTS.headsetRemoved, (e) => {
      headsets.value = headsets.value.filter((h) => h.id !== e.payload);
    }),
  );
  unlisten.push(await listen<EngineStatus>(EVENTS.status, (e) => (status.value = e.payload)));
  unlisten.push(
    await listen<{ path: string }>(EVENTS.captureFinished, (e) => (lastCapture.value = e.payload.path)),
  );

  const [s, list, st] = await Promise.all([api.getSettings(), api.getHeadsets(), api.getStatus()]);
  settings.value = s;
  headsets.value = list;
  status.value = st;
  // Let the first assignment pass without triggering a save.
  setTimeout(() => (loaded = true));
});

onBeforeUnmount(() => {
  unlisten.forEach((fn) => fn());
  clearTimeout(saveTimer);
});
</script>

<template>
  <div class="app">
    <header class="top">
      <div class="brand">
        <img src="/logo.svg" alt="" width="28" height="28" />
        <h1>BudPop</h1>
      </div>
      <div class="status" :class="{ ok: statusOk }">
        <span class="dot" />
        {{ statusText }}
      </div>
    </header>

    <main>
      <section>
        <h2>{{ t.dashboard.yourEarbuds }}</h2>
        <div v-if="headsets.length" class="list">
          <HeadsetCard
            v-for="h in headsets"
            :key="h.id"
            :headset="h"
            :color="settings?.modelColor ?? '#f4f4f2'"
            @preview="api.showHeadsetPopup"
          />
        </div>
        <div v-else class="panel empty">
          <p>{{ t.dashboard.empty }}</p>
          <p class="hint">{{ t.dashboard.emptyHint }}</p>
        </div>
      </section>

      <section v-if="settings" class="panel">
        <h2>{{ t.dashboard.popup }}</h2>

        <div class="row">
          <div>
            <div class="label">{{ t.dashboard.style }}</div>
            <div class="hint">{{ t.dashboard.styleHint }}</div>
          </div>
          <div class="segmented" role="radiogroup">
            <button :class="{ on: settings.popupMode === 'compact' }" @click="setMode('compact')">{{ t.dashboard.compact }}</button>
            <button :class="{ on: settings.popupMode === 'large' }" @click="setMode('large')">{{ t.dashboard.large }}</button>
          </div>
        </div>

        <div class="row">
          <div class="label">{{ t.dashboard.preview }}</div>
          <div class="buttons">
            <button class="btn" @click="preview('stem')">{{ t.dashboard.stem }}</button>
            <button class="btn" @click="preview('bean')">{{ t.dashboard.bean }}</button>
            <button class="btn" @click="preview('headphones')">{{ t.dashboard.headphones }}</button>
            <button class="btn" @click="preview('gamepad')">{{ t.dashboard.gamepad }}</button>
            <button class="btn" @click="preview('playstation')">{{ t.dashboard.playstation }}</button>
          </div>
        </div>

        <div class="row">
          <label class="label" for="duration">{{ t.dashboard.hideAfter }}</label>
          <div class="slider">
            <input id="duration" v-model.number="settings.popupDurationSecs" type="range" min="2" max="30" />
            <span>{{ settings.popupDurationSecs }} s</span>
          </div>
        </div>

        <div class="row">
          <div class="label">{{ t.dashboard.modelColor }}</div>
          <div class="colors">
            <button
              v-for="c in COLORS"
              :key="c"
              class="swatch"
              :class="{ on: settings.modelColor === c }"
              :style="{ background: c }"
              :title="c"
              @click="settings.modelColor = c"
            />
            <input v-model="settings.modelColor" type="color" :title="t.dashboard.customColor" />
          </div>
        </div>

        <label class="row toggle">
          <span class="label">{{ t.dashboard.showOnConnect }}</span>
          <input v-model="settings.showOnConnect" type="checkbox" />
        </label>

        <label class="row toggle">
          <span>
            <span class="label">{{ t.dashboard.lowBatteryAlert }}</span>
            <span class="hint">{{ t.dashboard.lowBatteryHint(settings.lowBatteryThreshold) }}</span>
          </span>
          <input v-model="settings.lowBatteryAlert" type="checkbox" />
        </label>

        <div v-if="settings.lowBatteryAlert" class="row">
          <label class="label" for="threshold">{{ t.dashboard.alertLevel }}</label>
          <div class="slider">
            <input id="threshold" v-model.number="settings.lowBatteryThreshold" type="range" min="5" max="50" step="5" />
            <span>{{ settings.lowBatteryThreshold }}%</span>
          </div>
        </div>

        <label class="row toggle">
          <span>
            <span class="label">{{ t.dashboard.playstationBattery }}</span>
            <span class="hint">{{ t.dashboard.playstationBatteryHint }}</span>
          </span>
          <input v-model="settings.playstationBluetoothBattery" type="checkbox" />
        </label>

        <label class="row toggle">
          <span>
            <span class="label">{{ t.dashboard.taskbarIndicators }}</span>
            <span class="hint">{{ t.dashboard.taskbarIndicatorsHint }}</span>
          </span>
          <input v-model="settings.taskbarIndicators" type="checkbox" />
        </label>

        <label class="row toggle">
          <span class="label">{{ t.dashboard.launchAtLogin }}</span>
          <input v-model="settings.launchAtLogin" type="checkbox" />
        </label>

        <p v-if="saveError" class="error">{{ saveError }}</p>
      </section>

      <CapturePanel :capture="status?.capture ?? null" :last-capture="lastCapture" />

      <footer class="hint">{{ t.dashboard.disclaimer }}</footer>
    </main>
  </div>
</template>

<style>
body {
  background: var(--bg);
}
.panel {
  background: var(--surface);
  border: 1px solid var(--border);
  border-radius: 8px;
  padding: 16px 18px;
}
h2 {
  margin: 0 0 10px;
  font-family: var(--font-display);
  font-size: 16px;
  font-weight: 600;
}
.hint {
  font-size: 12.5px;
  color: var(--text-2);
  margin: 2px 0 0;
}
.btn {
  border: 1px solid var(--border);
  background: var(--surface-2);
  border-radius: 4px;
  padding: 5px 12px;
  cursor: pointer;
}
.btn:hover {
  filter: brightness(0.97);
}
.btn.accent {
  background: var(--accent);
  color: var(--accent-text);
  border-color: transparent;
}
.btn:disabled {
  opacity: 0.5;
  cursor: default;
}
</style>

<style scoped>
.app {
  max-width: 880px;
  margin: 0 auto;
  padding: 18px 24px 28px;
}
.top {
  display: flex;
  align-items: center;
  justify-content: space-between;
  margin-bottom: 18px;
}
.brand {
  display: flex;
  align-items: center;
  gap: 10px;
}
h1 {
  margin: 0;
  font-family: var(--font-display);
  font-size: 22px;
  font-weight: 600;
}
.status {
  display: flex;
  align-items: center;
  gap: 8px;
  font-size: 12.5px;
  color: var(--text-2);
}
.dot {
  width: 8px;
  height: 8px;
  border-radius: 50%;
  background: var(--mid);
}
.status.ok .dot {
  background: var(--ok);
}
main {
  display: flex;
  flex-direction: column;
  gap: 22px;
}
.list {
  display: grid;
  gap: 12px;
}
.empty p {
  margin: 0;
}
.row {
  display: flex;
  justify-content: space-between;
  align-items: center;
  gap: 20px;
  padding: 10px 0;
  border-top: 1px solid var(--border);
}
.row:first-of-type {
  border-top: 0;
}
.label {
  display: block;
  font-weight: 500;
}
.toggle {
  cursor: pointer;
}
.toggle input {
  width: 18px;
  height: 18px;
  accent-color: var(--accent);
}
.segmented {
  display: inline-flex;
  border: 1px solid var(--border);
  border-radius: 6px;
  overflow: hidden;
  flex: none;
}
.segmented button {
  border: 0;
  background: transparent;
  padding: 6px 16px;
  cursor: pointer;
}
.segmented button.on {
  background: var(--accent);
  color: var(--accent-text);
}
.buttons,
.colors {
  display: flex;
  gap: 8px;
  flex-wrap: wrap;
  justify-content: flex-end;
}
.slider {
  display: flex;
  align-items: center;
  gap: 10px;
  font-variant-numeric: tabular-nums;
}
.slider input {
  width: 200px;
  accent-color: var(--accent);
}
.slider span {
  min-width: 36px;
  text-align: right;
}
.swatch {
  width: 26px;
  height: 26px;
  border-radius: 50%;
  border: 1px solid var(--border);
  cursor: pointer;
}
.swatch.on {
  outline: 2px solid var(--accent);
  outline-offset: 2px;
}
.colors input[type="color"] {
  width: 30px;
  height: 28px;
  border: 0;
  padding: 0;
  background: transparent;
  cursor: pointer;
}
.error {
  color: var(--low);
}
footer {
  text-align: center;
}
</style>
