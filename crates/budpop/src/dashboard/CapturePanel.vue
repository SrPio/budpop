<script setup lang="ts">
import { computed, ref } from "vue";
import { api } from "../shared/api";
import { CAPTURE_NOTES, t } from "../shared/i18n";
import type { CaptureStatus } from "../shared/types";

const props = defineProps<{ capture: CaptureStatus | null; lastCapture: string | null }>();

const CAPTURE_SECONDS = 90;
const steps = t.capture.steps;

const step = ref(0);
const error = ref<string | null>(null);
const running = computed(() => props.capture !== null);

async function start() {
  error.value = null;
  step.value = 0;
  try {
    await api.startCapture(CAPTURE_SECONDS);
    await api.captureNote(`step 1: ${CAPTURE_NOTES[0]}`);
  } catch (e) {
    error.value = String(e);
  }
}

async function next() {
  if (step.value >= steps.length - 1) return;
  step.value += 1;
  await api.captureNote(`step ${step.value + 1}: ${CAPTURE_NOTES[step.value]}`);
}
</script>

<template>
  <section class="panel">
    <h2>{{ t.capture.title }}</h2>
    <p class="hint">{{ t.capture.hint }}</p>

    <ol class="steps">
      <li v-for="(text, i) in steps" :key="i" :class="{ current: running && i === step, done: running && i < step }">
        {{ text }}
      </li>
    </ol>

    <div class="actions">
      <template v-if="running && capture">
        <button class="btn accent" :disabled="step >= steps.length - 1" @click="next">{{ t.capture.next }}</button>
        <span class="progress">
          {{ t.capture.progress(capture.remainingSecs, capture.records) }}
        </span>
      </template>
      <template v-else>
        <button class="btn accent" @click="start">{{ t.capture.start }}</button>
        <button class="btn" @click="api.openCapturesFolder()">{{ t.capture.openFolder }}</button>
      </template>
    </div>
    <p v-if="!running && lastCapture" class="saved">{{ t.capture.saved(lastCapture) }}</p>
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
