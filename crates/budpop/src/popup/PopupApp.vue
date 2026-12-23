<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, onMounted, ref } from "vue";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { api, EVENTS } from "../shared/api";
import { modelName, t } from "../shared/i18n";
import { batteryItems, isGamepad, type HeadsetState, type PopupPayload } from "../shared/types";
import { renderSnapshot } from "../shared/scene";
import BatteryChip from "../shared/BatteryChip.vue";
import BatteryRing from "../shared/BatteryRing.vue";
import HeadsetCanvas from "../shared/HeadsetCanvas.vue";

/** Matches the CSS exit transition. */
const EXIT_MS = 260;

const payload = ref<PopupPayload | null>(null);
const visible = ref(false);
const hovered = ref(false);
let hideTimer: number | undefined;
let removeTimer: number | undefined;
const unlisten: UnlistenFn[] = [];

const headset = computed(() => payload.value?.headset ?? null);
const items = computed(() => (headset.value ? batteryItems(headset.value) : []));
const thumbnail = ref("");

const subtitle = computed(() => {
  if (!payload.value) return "";
  if (payload.value.reason === "low_battery") return t.popup.lowBattery;
  if (items.value.length === 0) {
    if (headset.value?.singleCharging) return t.battery.charging;
    // Some controllers never tell their battery.
    return headset.value && isGamepad(headset.value) ? t.popup.connected : t.popup.reading;
  }
  return payload.value.reason === "preview" ? t.popup.preview : t.popup.connected;
});

function scheduleHide() {
  clearTimeout(hideTimer);
  if (!payload.value || hovered.value) return;
  hideTimer = window.setTimeout(dismiss, payload.value.durationMs);
}

async function present(next: PopupPayload) {
  clearTimeout(removeTimer);
  if (next.mode === "compact") {
    // Render the still image first so the card never slides in empty.
    const { family, model } = next.headset;
    thumbnail.value = await renderSnapshot(family, next.modelColor, 144, model);
  }
  const restart = payload.value?.mode !== next.mode || !visible.value;
  payload.value = next;
  if (restart) {
    visible.value = false;
    await nextTick();
    requestAnimationFrame(() => requestAnimationFrame(() => (visible.value = true)));
  }
  scheduleHide();
}

function dismiss() {
  clearTimeout(hideTimer);
  visible.value = false;
  removeTimer = window.setTimeout(() => {
    // Unmounting the card also stops the 3D render loop.
    payload.value = null;
    api.hidePopup();
  }, EXIT_MS);
}

function onUpdate(state: HeadsetState) {
  if (payload.value && payload.value.headset.id === state.id) {
    payload.value = { ...payload.value, headset: state };
  }
}

function onEnter() {
  hovered.value = true;
  clearTimeout(hideTimer);
}

function onLeave() {
  hovered.value = false;
  scheduleHide();
}

onMounted(async () => {
  unlisten.push(await listen<PopupPayload>(EVENTS.popupShow, (e) => present(e.payload)));
  unlisten.push(await listen<HeadsetState>(EVENTS.headsetUpdated, (e) => onUpdate(e.payload)));
  const pending = await api.takePendingPopup();
  if (pending) present(pending);
});

onBeforeUnmount(() => {
  unlisten.forEach((fn) => fn());
  clearTimeout(hideTimer);
  clearTimeout(removeTimer);
});
</script>

<template>
  <div
    v-if="payload && headset"
    class="card"
    :class="[payload.mode, { visible }]"
    role="status"
    @mouseenter="onEnter"
    @mouseleave="onLeave"
    @click="api.openDashboard()"
  >
    <button class="close" :title="t.popup.dismiss" @click.stop="dismiss">
      <svg viewBox="0 0 10 10" aria-hidden="true"><path d="M1 1l8 8M9 1L1 9" /></svg>
    </button>

    <template v-if="payload.mode === 'compact'">
      <img class="thumb" :src="thumbnail" alt="" draggable="false" />
      <div class="info">
        <div class="app">BudPop</div>
        <div class="title">{{ modelName(headset.model) }}</div>
        <div v-if="items.length" class="chips">
          <BatteryChip
            v-for="item in items"
            :key="item.key"
            :level="item.level"
            :step="item.step"
            :charging="item.charging"
            :label="item.short"
          />
        </div>
        <div v-else class="subtitle">{{ subtitle }}</div>
      </div>
    </template>

    <template v-else>
      <header>
        <div class="app">BudPop</div>
        <div class="title">{{ modelName(headset.model) }}</div>
        <div class="subtitle">{{ subtitle }}</div>
      </header>
      <div class="stage">
        <HeadsetCanvas :family="headset.family" :color="payload.modelColor" :model="headset.model" />
      </div>
      <div class="rings">
        <BatteryRing
          v-for="item in items"
          :key="item.key"
          :level="item.level"
          :step="item.step"
          :charging="item.charging"
          :label="item.label"
          :size="56"
        />
      </div>
    </template>
  </div>
</template>

<style>
.popup-body,
.popup-body #app {
  background: transparent;
  overflow: hidden;
  user-select: none;
}
</style>

<style scoped>
.card {
  position: absolute;
  inset: 16px;
  border-radius: 8px;
  background: var(--card);
  border: 1px solid var(--card-border);
  box-shadow: var(--card-shadow);
  cursor: default;
  opacity: 0;
  transform: translateX(calc(100% + 24px));
  transition:
    transform 260ms cubic-bezier(0.4, 0, 1, 1),
    opacity 200ms ease-in;
}
.card.visible {
  opacity: 1;
  transform: none;
  transition:
    transform 380ms cubic-bezier(0.1, 0.9, 0.2, 1),
    opacity 160ms ease-out;
}

.close {
  position: absolute;
  top: 6px;
  right: 6px;
  width: 24px;
  height: 24px;
  border: 0;
  border-radius: 4px;
  background: transparent;
  display: grid;
  place-items: center;
  opacity: 0;
  transition: opacity 120ms;
  z-index: 2;
}
.card:hover .close {
  opacity: 1;
}
.close:hover {
  background: var(--track);
}
.close svg {
  width: 9px;
  height: 9px;
  stroke: var(--text-2);
  stroke-width: 1.4;
  stroke-linecap: round;
}

.app {
  font-size: 11.5px;
  color: var(--text-2);
}
.title {
  font-family: var(--font-display);
  font-size: 15px;
  font-weight: 600;
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}
.subtitle {
  font-size: 12.5px;
  color: var(--text-2);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

/* Compact: toast sized, still image of the model. */
.compact {
  display: flex;
  align-items: center;
  gap: 12px;
  padding: 10px 14px 10px 8px;
}
.thumb {
  width: 64px;
  height: 64px;
  flex: none;
}
.compact .info {
  flex: 1;
  min-width: 0;
  display: flex;
  flex-direction: column;
  gap: 2px;
}
/* Keep the name clear of the close button. */
.compact .app,
.compact .title {
  padding-right: 18px;
}
/* Three chips fit on one line at 100%; with larger text they wrap instead of
   running past the card. */
.chips {
  display: flex;
  flex-wrap: wrap;
  gap: 2px 10px;
  margin-top: 4px;
}

/* Large: animated 3D scene and battery rings. */
.large {
  display: flex;
  flex-direction: column;
  padding: 12px 14px 12px;
}
.large header {
  padding-right: 24px;
}
.stage {
  flex: 1;
  min-height: 0;
  margin: 2px -14px 4px;
}
.rings {
  display: flex;
  justify-content: center;
  gap: 20px;
}
</style>
