<template>
  <span
    class="pwc"
    :class="{ animated }"
    :style="{ '--pwc-size': `${size}px`, '--pwc-color': color, '--pwc-clip-top': `${100 - pct}%` }"
    :role="showLabel ? 'img' : undefined"
    :aria-label="showLabel ? ariaLabel || `进度 ${pct}%` : undefined"
    :aria-hidden="showLabel ? undefined : 'true'"
  >
    <svg class="pwc-svg" :viewBox="`0 0 ${size} ${size}`" :width="size" :height="size" aria-hidden="true">
      <defs>
        <clipPath :id="clipId" clipPathUnits="userSpaceOnUse">
          <circle :cx="center" :cy="center" :r="radius" />
        </clipPath>
      </defs>
      <circle class="pwc-track" :cx="center" :cy="center" :r="radius" />
      <g v-if="pct > 0" :clip-path="`url(#${clipId})`">
        <g class="pwc-water" :style="{ transform: `translateY(${waterTop}px)` }">
          <rect class="pwc-body" x="0" y="0" :width="size" :height="size" />
          <template v-if="pct < 100">
            <ellipse class="pwc-wave back" :cx="center" cy="0" :rx="waveRx" :ry="waveRy" />
            <ellipse class="pwc-wave" :cx="center" cy="0" :rx="waveRx" :ry="waveRy" />
          </template>
        </g>
      </g>
      <circle class="pwc-ring" :cx="center" :cy="center" :r="radius" />
    </svg>
    <span v-if="showLabel" class="pwc-label" aria-hidden="true">
      <span class="pwc-label-layer pwc-label-base">{{ pct }}%</span>
      <span class="pwc-label-layer pwc-label-water">{{ pct }}%</span>
    </span>
  </span>
</template>

<script setup lang="ts">
import { computed } from 'vue'

const props = withDefaults(defineProps<{
  percent: number
  size?: number
  color?: string
  showLabel?: boolean
  animated?: boolean
  ariaLabel?: string
}>(), {
  size: 64,
  color: 'var(--ui-primary, #3185ed)',
  showLabel: false,
  animated: false,
  ariaLabel: ''
})

const pct = computed(() => Math.min(100, Math.max(0, Math.round(Number(props.percent) || 0))))
const center = computed(() => props.size / 2)
const radius = computed(() => props.size / 2 - 1.5)
const waterTop = computed(() => center.value + radius.value - (2 * radius.value * pct.value) / 100)
const waveRx = computed(() => props.size * 0.78)
const waveRy = computed(() => Math.max(1.2, props.size * 0.05))
const clipId = `pwc-clip-${crypto.randomUUID()}`
</script>

<style scoped>
.pwc { position: relative; display: inline-grid; place-items: center; flex: 0 0 auto; width: var(--pwc-size); height: var(--pwc-size); border-radius: 50%; line-height: 1; }
.pwc-svg { display: block; width: 100%; height: 100%; overflow: visible; }
.pwc-track { fill: color-mix(in srgb, var(--pwc-color) 12%, #f4f8fd); }
.pwc-body { fill: color-mix(in srgb, var(--pwc-color) 80%, #153f6e); }
.pwc-ring { fill: none; stroke: color-mix(in srgb, var(--pwc-color) 42%, white); stroke-width: 1.5; }
.pwc-water { transition: transform .35s cubic-bezier(.4, 0, .2, 1); will-change: transform; }
.pwc-wave { fill: rgba(255, 255, 255, .26); }
.pwc-wave.back { fill: rgba(255, 255, 255, .14); }
.pwc.animated .pwc-wave { animation: pwc-wave-drift 3.4s ease-in-out infinite alternate; }
.pwc.animated .pwc-wave.back { animation-duration: 4.8s; animation-direction: alternate-reverse; }
.pwc-label { position: absolute; inset: 0; display: grid; font-size: calc(var(--pwc-size) * .27); font-weight: 700; font-variant-numeric: tabular-nums; line-height: 1; pointer-events: none; }
.pwc-label-layer { grid-area: 1 / 1; display: grid; place-items: center; }
.pwc-label-base { color: #2b425c; }
.pwc-label-water { color: #fff; clip-path: inset(var(--pwc-clip-top) 0 0 0); text-shadow: 0 1px 2px rgba(15, 50, 88, .25); }
@keyframes pwc-wave-drift {
  from { transform: translateX(calc(var(--pwc-size) * -.07)); }
  to { transform: translateX(calc(var(--pwc-size) * .07)); }
}
@media (prefers-reduced-motion: reduce) {
  .pwc-water { transition: none; }
  .pwc.animated .pwc-wave { animation: none; }
}
</style>
