<script setup lang="ts">
import { computed } from "vue";
import { levelTone } from "./types";

const props = defineProps<{ level: number; step?: string; charging: boolean; label: string }>();
const tone = computed(() => (props.charging ? "ok" : levelTone(props.level)));
</script>

<template>
  <div class="chip" :class="`tone-${tone}`">
    <span v-if="label" class="label">{{ label }}</span>
    <span class="battery" aria-hidden="true">
      <span class="fill" :style="{ width: `${Math.min(level, 100)}%` }" />
      <svg v-if="charging" class="bolt" viewBox="0 0 10 16"><path d="M6 0 0 9h4l-1 7 7-10H6l1-6z" /></svg>
    </span>
    <span class="pct">{{ step ?? `${level}%` }}</span>
  </div>
</template>

<style scoped>
.chip {
  display: inline-flex;
  align-items: center;
  gap: 5px;
  font-size: 12.5px;
  font-variant-numeric: tabular-nums;
  white-space: nowrap;
}
.label {
  color: var(--text-2);
  font-weight: 600;
}
.battery {
  position: relative;
  width: 22px;
  height: 11px;
  border: 1.5px solid var(--text-2);
  border-radius: 3px;
  padding: 1px;
  display: inline-flex;
  align-items: center;
}
.battery::after {
  content: "";
  position: absolute;
  right: -4px;
  top: 2.5px;
  width: 2px;
  height: 4px;
  border-radius: 0 1px 1px 0;
  background: var(--text-2);
}
.fill {
  height: 100%;
  border-radius: 1px;
  background: var(--tone);
  transition: width 700ms cubic-bezier(0.2, 0.8, 0.2, 1);
}
.bolt {
  position: absolute;
  left: 50%;
  top: 50%;
  width: 6px;
  height: 9px;
  transform: translate(-50%, -50%);
  fill: var(--text);
  stroke: var(--card, #fff);
  stroke-width: 1.5;
  paint-order: stroke;
}
.pct {
  font-weight: 600;
}
</style>
