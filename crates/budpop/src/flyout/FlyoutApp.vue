<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, onMounted, ref } from "vue";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { api, EVENTS } from "../shared/api";
import { batteryItems, type HeadsetState } from "../shared/types";
import { renderSnapshot } from "../shared/scene";
import BatteryChip from "../shared/BatteryChip.vue";

/** Transparent margin around the card, so its shadow is not clipped. */
const MARGIN = 12;

const headsets = ref<HeadsetState[]>([]);
const thumbs = ref<Record<string, string>>({});
const color = ref("#f4f4f2");
const card = ref<HTMLElement | null>(null);
const unlisten: UnlistenFn[] = [];
let open = false;
let lastHeight = 0;

const connected = computed(() => headsets.value.filter((h) => h.connected));

async function loadThumbs() {
  const entries = await Promise.all(
    connected.value.map(async (h) => [h.id, await renderSnapshot(h.family, color.value, 96, h.model)] as const),
  );
  thumbs.value = Object.fromEntries(entries);
}

/** Tells the window how tall the card is; the first call also shows it. */
async function fit(force = false) {
  await nextTick();
  if (!card.value) return;
  const height = Math.ceil(card.value.getBoundingClientRect().height) + MARGIN * 2;
  if (!force && height === lastHeight) return;
  lastHeight = height;
  await api.showFlyout(height);
}

async function onOpen() {
  const [list, settings] = await Promise.all([api.getHeadsets(), api.getSettings()]);
  headsets.value = list;
  color.value = settings.modelColor;
  await loadThumbs();
  open = true;
  await fit(true);
}

async function upsert(state: HeadsetState) {
  const i = headsets.value.findIndex((h) => h.id === state.id);
  if (i >= 0) headsets.value[i] = state;
  else headsets.value.push(state);
  if (state.connected && !thumbs.value[state.id]) await loadThumbs();
  if (open) fit();
}

function remove(id: string) {
  headsets.value = headsets.value.filter((h) => h.id !== id);
  if (open) fit();
}

function onKey(e: KeyboardEvent) {
  if (e.key === "Escape") api.hideFlyout();
}

function onBlur() {
  open = false;
}

onMounted(async () => {
  unlisten.push(await listen(EVENTS.flyoutOpen, onOpen));
  unlisten.push(await listen<HeadsetState>(EVENTS.headsetUpdated, (e) => upsert(e.payload)));
  unlisten.push(await listen<string>(EVENTS.headsetRemoved, (e) => remove(e.payload)));
  window.addEventListener("keydown", onKey);
  window.addEventListener("blur", onBlur);
});

onBeforeUnmount(() => {
  unlisten.forEach((fn) => fn());
  window.removeEventListener("keydown", onKey);
  window.removeEventListener("blur", onBlur);
});
</script>

<template>
  <div ref="card" class="card" role="dialog" aria-label="Battery levels">
    <header>
      <span class="app">BudPop</span>
    </header>

    <ul v-if="connected.length" class="list">
      <li v-for="headset in connected" :key="headset.id" class="row">
        <img v-if="thumbs[headset.id]" class="thumb" :src="thumbs[headset.id]" alt="" draggable="false" />
        <div v-else class="thumb" />
        <div class="info">
          <div class="name" :title="headset.model">{{ headset.model }}</div>
          <div v-if="batteryItems(headset).length" class="chips">
            <BatteryChip
              v-for="item in batteryItems(headset)"
              :key="item.key"
              :level="item.level"
              :charging="item.charging"
              :label="item.short"
            />
          </div>
          <div v-else class="muted">Reading battery…</div>
        </div>
      </li>
    </ul>

    <div v-else class="empty">
      <div class="empty-title">No earbuds connected</div>
      <div class="muted">Connect them in the Windows Bluetooth settings to see their battery here.</div>
    </div>

    <footer>
      <button class="link" @click="api.openDashboard()">Open BudPop</button>
    </footer>
  </div>
</template>

<style>
.flyout-body,
.flyout-body #app {
  background: transparent;
  overflow: hidden;
  user-select: none;
}
</style>

<style scoped>
.card {
  position: absolute;
  top: 12px;
  left: 12px;
  right: 12px;
  border-radius: 8px;
  background: var(--card);
  border: 1px solid var(--card-border);
  box-shadow: var(--card-shadow);
  cursor: default;
  animation: rise 180ms cubic-bezier(0.1, 0.9, 0.2, 1);
}
@keyframes rise {
  from {
    opacity: 0;
    transform: translateY(8px);
  }
}

header {
  padding: 12px 16px 4px;
}
.app {
  font-size: 12px;
  font-weight: 600;
  color: var(--text-2);
}

.list {
  list-style: none;
  margin: 0;
  padding: 4px 8px;
}
.row {
  display: flex;
  align-items: center;
  gap: 10px;
  padding: 6px 8px;
  border-radius: 6px;
}
.thumb {
  width: 48px;
  height: 48px;
  flex: none;
}
.info {
  flex: 1;
  min-width: 0;
  display: flex;
  flex-direction: column;
  gap: 4px;
}
.name {
  font-family: var(--font-display);
  font-size: 14px;
  font-weight: 600;
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}
.chips {
  display: flex;
  flex-wrap: wrap;
  gap: 2px 8px;
}

.empty {
  padding: 8px 16px 12px;
}
.empty-title {
  font-weight: 600;
  margin-bottom: 2px;
}
.muted {
  font-size: 12.5px;
  color: var(--text-2);
}

footer {
  border-top: 1px solid var(--card-border);
  padding: 6px 8px;
  display: flex;
  justify-content: flex-end;
}
.link {
  border: 0;
  background: transparent;
  color: var(--accent);
  font-size: 13px;
  padding: 6px 10px;
  border-radius: 4px;
}
.link:hover {
  background: var(--track);
}
</style>
