<template>
  <div :class="['date-field', { block }]">
    <button
      ref="trigger"
      class="date-field-trigger"
      type="button"
      :aria-label="triggerAriaLabel"
      aria-haspopup="dialog"
      :aria-expanded="open"
      :aria-controls="panelId"
      @click="toggle"
    >
      <CalendarDays :size="15" />
      <span :class="{ placeholder: !hasValue }">{{ displayText }}</span>
      <ChevronDown :size="14" class="date-field-chevron" :class="{ open }" />
    </button>

    <Teleport to="body">
      <section
        v-if="open"
        :id="panelId"
        ref="panel"
        class="date-field-panel"
        :style="panelStyle"
        role="dialog"
        aria-modal="false"
        :aria-label="ariaLabel"
      >
        <header class="date-field-head">
          <button type="button" title="上一月" aria-label="上一月" :disabled="!canMoveMonth(-1)" @click="moveMonth(-1)"><ChevronLeft :size="17" /></button>
          <strong>{{ monthLabel }}</strong>
          <button type="button" title="下一月" aria-label="下一月" :disabled="!canMoveMonth(1)" @click="moveMonth(1)"><ChevronRight :size="17" /></button>
        </header>
        <div class="date-field-weekdays" aria-hidden="true"><span v-for="weekday in weekdays" :key="weekday">{{ weekday }}</span></div>
        <div class="date-field-days" role="group" :aria-label="monthLabel">
          <button
            v-for="day in calendarDays"
            :key="day.date"
            type="button"
            :data-date="day.date"
            :class="{ muted: !day.currentMonth, today: day.date === today, selected: day.date === modelValue }"
            :disabled="day.disabled"
            :aria-label="formatAriaDate(day.date)"
            :aria-pressed="day.date === modelValue"
            @click="selectDate(day.date)"
            @keydown="handleDayKeydown($event, day.date)"
          >{{ day.day }}</button>
        </div>
        <footer>
          <button type="button" @click="selectDate(today)">今天</button>
          <button v-if="clearable" type="button" :disabled="!hasValue" @click="clear">清除</button>
        </footer>
      </section>
    </Teleport>
  </div>
</template>

<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, ref, useId, watch } from 'vue'
import { CalendarDays, ChevronDown, ChevronLeft, ChevronRight } from 'lucide-vue-next'

const props = withDefaults(defineProps<{
  modelValue?: string | null
  placeholder?: string
  ariaLabel?: string
  min?: string
  max?: string
  clearable?: boolean
  block?: boolean
}>(), { modelValue: '', placeholder: '选择日期', ariaLabel: '选择日期', min: '', max: '', clearable: false, block: false })

const emit = defineEmits<{ 'update:modelValue': [value: string] }>()
const weekdays = ['一', '二', '三', '四', '五', '六', '日']
const dayOffsets: Record<string, number> = { ArrowLeft: -1, ArrowRight: 1, ArrowUp: -7, ArrowDown: 7 }
const today = ref(dateString(new Date()))
const panelId = useId()
const trigger = ref<HTMLElement | null>(null)
const panel = ref<HTMLElement | null>(null)
const open = ref(false)
const displayedMonth = ref(startOfMonth(parseDate(props.modelValue || '') || new Date()))
const focusedDate = ref(props.modelValue || '')
const panelStyle = ref<Record<string, string>>({ visibility: 'hidden' })
let positionFrame = 0

const hasValue = computed(() => Boolean(parseDate(props.modelValue || '')))
const displayText = computed(() => {
  const date = parseDate(props.modelValue || '')
  return date ? `${date.getFullYear()}/${pad(date.getMonth() + 1)}/${pad(date.getDate())}` : props.placeholder
})
const triggerAriaLabel = computed(() => hasValue.value ? `${props.ariaLabel}，${formatAriaDate(props.modelValue || '')}` : props.ariaLabel)
const monthLabel = computed(() => `${displayedMonth.value.getFullYear()}年${displayedMonth.value.getMonth() + 1}月`)
const calendarDays = computed(() => {
  const first = new Date(displayedMonth.value.getFullYear(), displayedMonth.value.getMonth(), 1)
  const start = new Date(first)
  start.setDate(1 - ((first.getDay() + 6) % 7))
  return Array.from({ length: 42 }, (_, index) => {
    const date = new Date(start)
    date.setDate(start.getDate() + index)
    const value = dateString(date)
    return { date: value, day: date.getDate(), currentMonth: date.getMonth() === displayedMonth.value.getMonth(), disabled: !isDateAvailable(value) }
  })
})

watch(() => props.modelValue, () => {
  if (open.value) schedulePosition()
})

function toggle() {
  if (open.value) close(false)
  else void show()
}

async function show() {
  today.value = dateString(new Date())
  focusedDate.value = clampDate(props.modelValue || today.value)
  displayedMonth.value = startOfMonth(parseDate(focusedDate.value) || new Date())
  open.value = true
  document.addEventListener('pointerdown', closeOnOutsideClick)
  document.addEventListener('focusin', closeOnOutsideFocus)
  window.addEventListener('keydown', handleWindowKeydown, true)
  window.addEventListener('resize', schedulePosition)
  window.addEventListener('scroll', schedulePosition, true)
  await nextTick()
  if (!open.value) return
  updatePosition()
  await nextTick()
  focusDay(focusedDate.value)
}

function close(restoreFocus: boolean) {
  if (!open.value) return
  open.value = false
  removeOpenListeners()
  if (restoreFocus) void nextTick(() => trigger.value?.focus())
}

function selectDate(value: string) {
  if (!isDateAvailable(value)) return
  emit('update:modelValue', value)
  close(true)
}

function clear() {
  emit('update:modelValue', '')
  close(true)
}

function moveMonth(offset: number) {
  if (!canMoveMonth(offset)) return
  const next = new Date(displayedMonth.value.getFullYear(), displayedMonth.value.getMonth() + offset, 1)
  displayedMonth.value = startOfMonth(next)
  schedulePosition()
}

function handleDayKeydown(event: KeyboardEvent, value: string) {
  const offset = dayOffsets[event.key]
  if (!offset) return
  event.preventDefault()
  const date = parseDate(value)
  if (!date) return
  date.setDate(date.getDate() + offset)
  const next = clampDate(dateString(date))
  focusedDate.value = next
  displayedMonth.value = startOfMonth(parseDate(next) || date)
  void nextTick(() => focusDay(next))
}

function handleWindowKeydown(event: KeyboardEvent) {
  if (event.key !== 'Escape' || !open.value) return
  event.preventDefault()
  event.stopPropagation()
  close(true)
}

function closeOnOutsideClick(event: PointerEvent) {
  const target = event.target as Node
  if (!trigger.value?.contains(target) && !panel.value?.contains(target)) close(false)
}

function closeOnOutsideFocus(event: FocusEvent) {
  const target = event.target as Node
  if (!trigger.value?.contains(target) && !panel.value?.contains(target)) close(false)
}

function focusDay(value: string) {
  panel.value?.querySelector<HTMLElement>(`[data-date="${value}"]`)?.focus({ preventScroll: true })
}

function schedulePosition() {
  window.cancelAnimationFrame(positionFrame)
  positionFrame = window.requestAnimationFrame(updatePosition)
}

function updatePosition() {
  positionFrame = 0
  if (!open.value || !trigger.value) return
  const margin = 8
  const gap = 8
  const rect = trigger.value.getBoundingClientRect()
  const width = Math.min(272, window.innerWidth - margin * 2)
  const height = panel.value?.offsetHeight || 348
  const left = Math.max(margin, Math.min(rect.left, window.innerWidth - width - margin))
  const below = window.innerHeight - rect.bottom - gap - margin
  const above = rect.top - gap - margin
  const top = below >= height || below >= above
    ? Math.min(rect.bottom + gap, window.innerHeight - height - margin)
    : Math.max(margin, rect.top - height - gap)
  panelStyle.value = { width: `${width}px`, left: `${left}px`, top: `${Math.max(margin, top)}px`, visibility: 'visible' }
}

function canMoveMonth(offset: number) {
  if (!props.min && !props.max) return true
  const target = new Date(displayedMonth.value.getFullYear(), displayedMonth.value.getMonth() + offset, 1)
  const year = target.getFullYear()
  const month = target.getMonth() + 1
  const first = `${year}-${pad(month)}-01`
  const last = dateString(new Date(year, month, 0))
  return (!props.max || first <= props.max) && (!props.min || last >= props.min)
}

function isDateAvailable(value: string) {
  return (!props.min || value >= props.min) && (!props.max || value <= props.max)
}

function clampDate(value: string) {
  if (props.min && value < props.min) return props.min
  if (props.max && value > props.max) return props.max
  return value
}

function parseDate(value: string) {
  if (!/^\d{4}-\d{2}-\d{2}$/.test(value)) return null
  const [year, month, day] = value.split('-').map(Number)
  const date = new Date(year, month - 1, day, 12)
  return date.getFullYear() === year && date.getMonth() + 1 === month && date.getDate() === day ? date : null
}

function startOfMonth(value: Date) { return new Date(value.getFullYear(), value.getMonth(), 1) }
function dateString(value: Date) { return `${value.getFullYear()}-${pad(value.getMonth() + 1)}-${pad(value.getDate())}` }
function pad(value: number) { return String(value).padStart(2, '0') }
function formatAriaDate(value: string) {
  const date = parseDate(value)
  return date ? `${date.getFullYear()}年${date.getMonth() + 1}月${date.getDate()}日，星期${weekdays[(date.getDay() + 6) % 7]}` : value
}

function removeOpenListeners() {
  document.removeEventListener('pointerdown', closeOnOutsideClick)
  document.removeEventListener('focusin', closeOnOutsideFocus)
  window.removeEventListener('keydown', handleWindowKeydown, true)
  window.removeEventListener('resize', schedulePosition)
  window.removeEventListener('scroll', schedulePosition, true)
  window.cancelAnimationFrame(positionFrame)
  positionFrame = 0
}

onBeforeUnmount(removeOpenListeners)
</script>

<style scoped>
.date-field { position: relative; display: inline-flex; }
.date-field.block { display: block; width: 100%; }
.date-field-trigger { display: inline-flex; width: var(--date-field-width, 132px); height: 34px; align-items: center; padding: 0 9px; border: 1px solid var(--ui-line, #dfe3e9); border-radius: 6px; background: var(--ui-surface-soft, #fbfcfd); color: #354150; gap: 7px; font-size: 12px; font-variant-numeric: tabular-nums; text-align: left; transition: border-color .16s, box-shadow .16s, background .16s; }
.date-field.block .date-field-trigger { width: 100%; height: 37px; padding: 0 10px; border-radius: 7px; font-size: 13px; }
.date-field-trigger:hover { border-color: #a8c8ed; background: #fbfdff; }
.date-field-trigger:focus-visible, .date-field-trigger[aria-expanded="true"] { border-color: #70aaf1; box-shadow: 0 0 0 3px rgba(52, 133, 234, .12); outline: 0; }
.date-field-trigger > svg:first-child { flex: 0 0 auto; color: #8a96a3; }
.date-field-trigger > span { min-width: 0; flex: 1; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.date-field-trigger > span.placeholder { color: #97a2ae; }
.date-field-chevron { flex: 0 0 auto; color: #9ba7b3; transition: transform .16s; }
.date-field-chevron.open { transform: rotate(180deg); }
.date-field-panel { position: fixed; z-index: 1200; padding: 12px; border: 1px solid #d8e2ed; border-radius: 8px; background: #fff; box-shadow: 0 18px 44px rgba(24, 43, 65, .2); }
.date-field-head { display: flex; align-items: center; justify-content: space-between; padding-bottom: 10px; border-bottom: 1px solid #edf1f5; gap: 6px; }
.date-field-head strong { color: #354150; font-size: 13px; font-weight: 650; }
.date-field-head button { display: grid; width: 30px; height: 30px; place-items: center; border-radius: 6px; background: transparent; color: #718091; }
.date-field-head button:hover:not(:disabled) { background: var(--ui-primary-soft, #edf5ff); color: var(--ui-primary, #2f80ed); }
.date-field-head button:disabled { cursor: not-allowed; opacity: .34; }
.date-field-weekdays, .date-field-days { display: grid; grid-template-columns: repeat(7, minmax(0, 1fr)); text-align: center; }
.date-field-weekdays { padding: 10px 0 4px; color: #98a4af; font-size: 11px; font-weight: 700; }
.date-field-days { gap: 2px; }
.date-field-days button { width: 34px; height: 34px; justify-self: center; border-radius: 50%; background: transparent; color: #46576a; font-size: 12px; font-variant-numeric: tabular-nums; transition: background .14s, color .14s, box-shadow .14s; }
.date-field-days button:hover:not(:disabled) { background: var(--ui-primary-soft, #edf5ff); color: var(--ui-primary, #2f80ed); }
.date-field-days button:focus-visible { outline: 2px solid #7eb3ee; outline-offset: 1px; }
.date-field-days button.muted { color: #bdc6cf; }
.date-field-days button.today { box-shadow: inset 0 0 0 1px #a7c9ef; color: var(--ui-primary, #2f80ed); font-weight: 700; }
.date-field-days button.selected { background: var(--ui-primary, #2f80ed); box-shadow: 0 4px 10px rgba(47, 128, 237, .25); color: #fff; font-weight: 700; }
.date-field-days button:disabled { cursor: not-allowed; color: #d7dde3; }
.date-field-panel footer { display: flex; align-items: center; justify-content: space-between; margin-top: 8px; padding-top: 9px; border-top: 1px solid #edf1f5; gap: 8px; }
.date-field-panel footer button { min-height: 28px; padding: 0 10px; border-radius: 5px; background: var(--ui-primary-soft, #edf5ff); color: var(--ui-primary, #2f80ed); font-size: 11px; font-weight: 700; }
.date-field-panel footer button:last-child { margin-left: auto; }
.date-field-panel footer button:hover:not(:disabled) { background: #dcecff; }
.date-field-panel footer button:disabled { cursor: not-allowed; opacity: .45; }
@media (prefers-reduced-motion: reduce) {
  .date-field-trigger, .date-field-chevron, .date-field-days button { transition: none; }
}
</style>
