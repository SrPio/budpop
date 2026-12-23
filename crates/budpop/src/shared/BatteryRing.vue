<script setup lang="ts">
import { computed, onMounted, ref } from "vue";
import { t } from "./i18n";
import { levelTone } from "./types";

const props = withDefaults(
  defineProps<{ level: number; step?: string; charging: boolean; label: string; size?: number }>(),
  { size: 64 },
);

const stroke = 5;
const radius = computed(() => (props.size - stroke) / 2);
const circumference = computed(() => 2 * Math.PI * radius.value);
// Start empty and fill on the next frame so the ring animates in.
const shown = ref(false);
onMounted(() => requestAnimationFrame(() => (shown.value = true)));
const offset = computed(() =>
  shown.value ? circumference.value * (1 - Math.min(props.level, 100) / 100) : circumference.value,
);
const tone = computed(() => (props.charging ? "ok" : levelTone(props.level)));
</script>

<template>
  <div class="ring" :class="`tone-${tone}`" :style="{ width: `${size}px` }">
    <svg :width="size" :height="size" :viewBox="`0 0 ${size} ${size}`" aria-hidden="true">
      <circle class="track" :cx="size / 2" :cy="size / 2" :r="radius" :stroke-width="stroke" />
      <circle
        class="value"
        :cx="size / 2"
        :cy="size / 2"
        :r="radius"
        :stroke-width="stroke"
        :stroke-dasharray="circumference"
        :stroke-dashoffset="offset"
      />
    </svg>
    <div class="center" :style="{ height: `${size}px` }">
      <svg v-if="charging" class="bolt" viewBox="0 0 10 16" :aria-label="t.battery.charging">
        <path d="M6 0 0 9h4l-1 7 7-10H6l1-6z" />
      </svg>
      <span v-if="step" class="pct step">{{ step }}</span>
      <span v-else class="pct">{{ level }}<small>%</small></span>
    </div>
    <div class="label">{{ label }}</div>
  </div>
</template>

<style scoped>
.ring {
  position: relative;
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: 4px;
}
svg {
  transform: rotate(-90deg);
}
.track {
  fill: none;
  stroke: var(--track);
}
.value {
  fill: none;
  stroke: var(--tone);
  stroke-linecap: round;
  transition: stroke-dashoffset 900ms cubic-bezier(0.2, 0.8, 0.2, 1);
}
.center {
  position: absolute;
  top: 0;
  left: 0;
  right: 0;
  display: flex;
  /* The bolt sits above the number so the ring keeps room on both sides. */
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: 2px;
}
.pct {
  line-height: 1;
  font-family: var(--font-display);
  font-weight: 600;
  font-size: 15px;
  font-variant-numeric: tabular-nums;
}
.pct.step {
  font-size: 12px;
}
.pct small {
  font-size: 10px;
  font-weight: 500;
  color: var(--text-2);
}
.bolt {
  width: 7px;
  height: 10px;
  transform: none;
  fill: var(--ok);
}
.label {
  font-size: 12px;
  color: var(--text-2);
}
</style>
