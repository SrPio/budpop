<script setup lang="ts">
import { onBeforeUnmount, onMounted, ref, watch } from "vue";
import { HeadsetScene } from "./scene";
import type { ShapeFamily } from "./types";

const props = defineProps<{ family: ShapeFamily; color: string; model?: string }>();
const canvas = ref<HTMLCanvasElement>();
let scene: HeadsetScene | undefined;
/** Increments on every mount so a slow model load cannot attach late. */
let generation = 0;

async function mount() {
  const current = ++generation;
  scene?.dispose();
  scene = undefined;
  if (!canvas.value) return;
  const next = await HeadsetScene.create(canvas.value, props.family, props.color, props.model);
  if (current !== generation) {
    next.dispose();
    return;
  }
  scene = next;
  scene.start();
}

onMounted(mount);
watch(() => [props.family, props.color, props.model], mount);
onBeforeUnmount(() => {
  generation++;
  scene?.dispose();
});
</script>

<template>
  <canvas ref="canvas" class="headset-canvas" />
</template>

<style scoped>
.headset-canvas {
  display: block;
  width: 100%;
  height: 100%;
}
</style>
