<script setup lang="ts">
import { computed, ref, watchEffect } from "vue";
import { modelName, t } from "../shared/i18n";
import { batteryItems, isGamepad, type HeadsetState } from "../shared/types";
import { renderSnapshot } from "../shared/scene";
import BatteryRing from "../shared/BatteryRing.vue";

const props = defineProps<{ headset: HeadsetState; color: string }>();
defineEmits<{ preview: [id: string] }>();

const items = computed(() => batteryItems(props.headset));
const image = ref("");
let request = 0;
watchEffect(async () => {
  const current = ++request;
  const { family, model } = props.headset;
  const url = await renderSnapshot(family, props.color, 192, model);
  // Ignore results of a request superseded by a newer one.
  if (current === request) image.value = url;
});
const inEar = computed(() => {
  const { leftInEar, rightInEar } = props.headset;
  if (leftInEar === null && rightInEar === null) return null;
  if (leftInEar && rightInEar) return t.headset.inEarBoth;
  if (leftInEar) return t.headset.inEarLeft;
  return rightInEar ? t.headset.inEarRight : t.headset.notInEar;
});
const emptyText = computed(() => {
  if (props.headset.singleCharging) return t.battery.charging;
  if (!isGamepad(props.headset)) return t.headset.waiting;
  const hint = props.headset.brand === "playstation" ? ` ${t.headset.playstationHint}` : "";
  return t.headset.noBattery + hint;
});
/** Name given in Windows, when it says more than the model, and wearing state. */
const meta = computed(() => {
  const { name, model } = props.headset;
  return [name === model ? null : name, inEar.value].filter(Boolean).join(" · ");
});
</script>

<template>
  <article class="headset">
    <img v-if="image" :src="image" alt="" class="image" draggable="false" />
    <div class="body">
      <div class="head">
        <div>
          <h3>{{ modelName(headset.model) }}</h3>
          <p v-if="meta" class="meta">
            {{ meta }}
          </p>
        </div>
        <button class="btn" @click="$emit('preview', headset.id)">{{ t.headset.showPopup }}</button>
      </div>
      <div v-if="items.length" class="rings">
        <BatteryRing
          v-for="item in items"
          :key="item.key"
          :level="item.level"
          :step="item.step"
          :charging="item.charging"
          :label="item.label"
          :size="62"
        />
      </div>
      <p v-else class="empty">{{ emptyText }}</p>
      <p class="source">{{ t.sources[headset.source] }}</p>
    </div>
  </article>
</template>

<style scoped>
.headset {
  display: flex;
  gap: 16px;
  padding: 16px;
  background: var(--surface);
  border: 1px solid var(--border);
  border-radius: 8px;
}
.image {
  width: 112px;
  height: 112px;
  flex: none;
}
.body {
  flex: 1;
  min-width: 0;
  display: flex;
  flex-direction: column;
  gap: 10px;
}
.head {
  display: flex;
  justify-content: space-between;
  gap: 12px;
  align-items: flex-start;
}
h3 {
  margin: 0;
  font-family: var(--font-display);
  font-size: 17px;
  font-weight: 600;
}
.meta,
.source,
.empty {
  margin: 2px 0 0;
  font-size: 12.5px;
  color: var(--text-2);
}
.rings {
  display: flex;
  gap: 22px;
}
</style>
