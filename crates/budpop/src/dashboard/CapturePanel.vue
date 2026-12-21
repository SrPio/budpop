<script setup lang="ts">
import { computed, ref } from "vue";
import { api } from "../shared/api";
import type { CaptureStatus } from "../shared/types";

const props = defineProps<{ capture: CaptureStatus | null; lastCapture: string | null }>();

const CAPTURE_SECONDS = 90;
const STEPS = [
  "Put both earbuds in the case and close the lid. Wait 10 seconds.",
  "Open the lid and leave it open.",
  "Take one earbud out of the case.",
  "Take the other earbud out and let them connect to this PC.",
  "Write down the battery levels your phone (or the earbuds app) shows.",
];

const step = ref(0);
const error = ref<string | null>(null);
const running = computed(() => props.capture !== null);

async function start() {
  error.value = null;
  step.value = 0;
  try {
    await api.startCapture(CAPTURE_SECONDS);
    await api.captureNote(`step 1: ${STEPS[0]}`);
  } catch (e) {
    error.value = String(e);
  }
}

async function next() {
  if (step.value >= STEPS.length - 1) return;
  step.value += 1;
  await api.captureNote(`step ${step.value + 1}: ${STEPS[step.value]}`);
}
</script>

<template>
  <section class="panel">
    <h2>Teach BudPop a new headset</h2>
    <p class="hint">
      Some earbuds (for example Redmi Buds) do not document how they broadcast their battery. Record
      what your earbuds send while you follow the steps, then share the file so support can be added.
      Bluetooth addresses are anonymised in the file.
    </p>

    <ol class="steps">
      <li v-for="(text, i) in STEPS" :key="i" :class="{ current: running && i === step, done: running && i < step }">
        {{ text }}
      </li>
    </ol>

    <div class="actions">
      <template v-if="running && capture">
        <button class="btn accent" :disabled="step >= STEPS.length - 1" @click="next">Next step</button>
        <span class="progress">
          Recording · {{ capture.remainingSecs }} s left · {{ capture.records }} packets
        </span>
      </template>
      <template v-else>
        <button class="btn accent" @click="start">Start recording</button>
        <button class="btn" @click="api.openCapturesFolder()">Open captures folder</button>
      </template>
    </div>
    <p v-if="!running && lastCapture" class="saved">Saved to {{ lastCapture }}</p>
    <p v-if="error" class="error">{{ error }}</p>
  </section>
</template>

<style scoped>
.steps {
  margin: 12px 0;
  padding-left: 22px;
  display: flex;
  flex-direction: column;
  gap: 6px;
  color: var(--text-2);
}
.steps li.current {
  color: var(--text);
  font-weight: 600;
}
.steps li.done {
  text-decoration: line-through;
}
.actions {
  display: flex;
  align-items: center;
  gap: 10px;
  flex-wrap: wrap;
}
.progress,
.saved {
  font-size: 12.5px;
  color: var(--text-2);
  font-variant-numeric: tabular-nums;
}
.saved {
  word-break: break-all;
}
.error {
  color: var(--low);
}
</style>
