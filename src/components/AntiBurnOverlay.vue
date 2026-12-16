<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref } from "vue";
import { useBoardStore } from "@/stores/useBoardStore";
import { isSleepWindow } from "@/lib/time";

const board = useBoardStore();

const now = ref(Date.now());
const awakeUntil = ref(0);
let timer: number | undefined;

const isSleeping = computed(() => {
  const sleep = board.config.nightSleep;
  if (!sleep.enabled) return false;
  const hour = new Date(now.value).getHours();
  return isSleepWindow(hour, sleep.startHour, sleep.endHour);
});

/** 遮罩不透明度 = 1 - 内容可见度；交互后临时唤醒。 */
const overlayOpacity = computed(() => {
  if (!isSleeping.value || now.value < awakeUntil.value) return 0;
  return 1 - board.config.nightSleep.dimOpacity;
});

function wake(): void {
  if (!isSleeping.value) return;
  awakeUntil.value = Date.now() + board.config.nightSleep.wakeSeconds * 1000;
}

onMounted(() => {
  timer = window.setInterval(() => {
    now.value = Date.now();
  }, 1000);
  window.addEventListener("pointermove", wake, { passive: true });
  window.addEventListener("mousedown", wake, true);
  window.addEventListener("wheel", wake, { passive: true });
  window.addEventListener("keydown", wake, true);
  window.addEventListener("touchstart", wake, { passive: true });
});

onUnmounted(() => {
  if (timer !== undefined) window.clearInterval(timer);
  window.removeEventListener("pointermove", wake);
  window.removeEventListener("mousedown", wake, true);
  window.removeEventListener("wheel", wake);
  window.removeEventListener("keydown", wake, true);
  window.removeEventListener("touchstart", wake);
});
</script>

<template>
  <div
    class="anti-burn"
    :style="{ opacity: overlayOpacity }"
    aria-hidden="true"
  ></div>
</template>

<style scoped>
.anti-burn {
  position: fixed;
  inset: 0;
  z-index: 80;
  background: #000;
  pointer-events: none;
  transition: opacity 600ms ease;
}
</style>
