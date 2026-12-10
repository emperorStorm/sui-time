<template>
  <!-- 旧 WebView 的离场过渡可能不触发 transitionend，导致节点残留；改用 display 切换，关闭只依赖样式更新。 -->
  <view v-show="visible && !suspended" :class="['sheet-layer', { 'is-closing': closing }]" :style="{ backgroundColor: `rgba(30, 44, 61, ${0.45 * (1 - Math.min(sheetOffset / 400, 1))})` }" @touchstart="beginSheetTouch" @pointerdown="beginSheetTouch" @keydown="beginSheetTouch" @click="guardSheetClick() && (requestClose())">
      <view :class="['sheet', { 'is-swiping': swipe.active }]" :style="{ '--sheet-offset': `${sheetOffset}px` }" @click.stop @touchmove="moveSheetSwipe" @touchend="endSheetSwipe" @touchcancel="cancelSheetSwipe">
      <view class="sheet-header" @touchstart="startSheetSwipe">
        <view class="sheet-grab" aria-hidden="true" />
        <view class="header-actions"><button class="sheet-close" aria-label="关闭" @touchstart.stop="beginSheetTouch" @click="guardSheetClick() && (requestClose())">×</button><view v-if="loaded && draft.id" class="sheet-delete" @touchstart.stop="beginSheetTouch" @click="guardSheetClick() && (remove())">删除</view></view>
        <text class="sheet-title">{{ task?.id || draft.id ? '编辑事项' : '新建事项' }}</text>
        <view v-if="loaded" class="sheet-save" @touchstart.stop="beginSheetTouch" @click="guardSheetClick() && (save())">{{ saving ? '保存中' : '保存' }}</view>
      </view>
      <scroll-view v-if="loaded" :class="['sheet-body', { 'is-busy': actionBusy }]" scroll-y :scroll-into-view="scrollTarget" :scroll-top="dragScrollTop" :scroll-with-animation="false" @scroll="onSubtaskScroll" @touchstart="startSheetSwipe($event, true)">
        <input @touchstart.stop="beginSheetTouch" class="title-input" v-model="draft.title" placeholder="输入事项名称" :maxlength="Math.max(120, draft.title.length)" @blur="flushDraft()" />
        <view class="sheet-row">
          <text class="row-label">◷ 日期</text>
          <picker @touchstart.stop="beginSheetTouch" mode="date" :value="draft.plannedDate || ''" @change="onDateChange">
            <view class="row-value">{{ draft.plannedDate || '未设置' }} ›</view>
          </picker>
        </view>
        <view @touchstart.stop="beginSheetTouch" class="option-grid time-types"><button v-for="[value, label] in [['all_day', '全天'], ['point', '时间点'], ['range', '时间段']]" :key="value" :class="['option-chip', { active: draft.scheduleKind === value }]" @click="guardSheetClick() && (setTime({ scheduleKind: value }))">{{ label }}</button></view>
        <view v-if="draft.scheduleKind !== 'all_day'" class="sheet-row"><text class="row-label">开始时间</text><picker @touchstart.stop="beginSheetTouch" mode="time" :value="draft.plannedTime || '09:00'" @change="setTime({ plannedTime: $event.detail.value })"><view class="row-value">{{ draft.plannedTime || '请选择' }} ›</view></picker></view>
        <view v-if="draft.scheduleKind === 'range'" class="sheet-row"><text class="row-label">结束时间</text><picker @touchstart.stop="beginSheetTouch" mode="time" :value="draft.plannedEndTime || '10:00'" @change="setTime({ plannedEndTime: $event.detail.value })"><view class="row-value">{{ draft.plannedEndTime || '请选择' }} ›</view></picker></view>
        <button @touchstart.stop="beginSheetTouch" class="clear-time" @click="guardSheetClick() && (setTime({ plannedDate: null, plannedTime: null, plannedEndTime: null, scheduleKind: 'all_day' }))">清除日期与时间</button>
        <template v-if="canRemind"><view class="sheet-row"><text class="row-label">♧ 是否提醒</text><switch @touchstart.stop="beginSheetTouch" :checked="draft.reminderOffsets.length > 0" color="#2996f6" @change="draft.reminderOffsets = $event.detail.value ? [0] : []" /></view><view v-if="draft.reminderOffsets.length" @touchstart.stop="beginSheetTouch" class="option-grid"><button v-for="[value, label] in reminderOptions" :key="value" :class="['option-chip', { active: draft.reminderOffsets.includes(value) }]" @click="guardSheetClick() && (toggleOffset(value))">{{ label }}</button></view><text class="permission-hint">{{ permissionMessage }}</text><view v-if="permissions.supported" @touchstart.stop="beginSheetTouch" class="permission-actions"><button v-if="!permissions.notifications" @click="guardSheetClick() && (allowNotifications())">允许系统通知</button><button v-if="!permissions.exactAlarm" @click="guardSheetClick() && (androidSettings('alarm'))">允许准时提醒</button><button @click="guardSheetClick() && (androidSettings('notifications'))">通知设置</button><button v-if="permissions.notifications" @click="guardSheetClick() && (testReminder())">测试通知</button></view></template>
        <view class="sheet-row">
          <text class="row-label">⌁ 重复</text>
        </view>
        <text v-if="advancedRule" class="permission-hint">当前规则：{{ advancedRuleDescription }}。{{ occurrence ? '当次编辑不能更改规则。' : '现有设置将保留；选择下方基本规则时需确认替换。' }}</text>
        <view @touchstart.stop="beginSheetTouch" class="option-grid">
          <view v-for="kind in repeatKinds" :key="kind" :class="['option-chip', !advancedRule && draft.repeatKind === kind ? 'active' : '']" @click="guardSheetClick() && (selectRepeatKind(kind))">
            <text>{{ repeatLabel(kind) }}</text>
          </view>
        </view>
        <view class="sheet-row">
          <text class="row-label">⚑ 优先级</text>
        </view>
        <view @touchstart.stop="beginSheetTouch" class="option-grid">
          <view v-for="[value, label] in priorities" :key="value" :class="['option-chip', draft.priority === value ? 'active' : '']" @click="guardSheetClick() && (draft.priority = value)">
            <text>{{ label }}</text>
          </view>
        </view>
        <view class="sheet-row">
          <text class="row-label">▦ 分类</text>
        </view>
        <view @touchstart.stop="beginSheetTouch" class="option-grid">
          <view :class="['option-chip', draft.categoryId === null ? 'active' : '']" @click="guardSheetClick() && (draft.categoryId = null)"><text>未分类</text></view>
          <view v-for="cat in categories" :key="cat.id" :class="['option-chip', draft.categoryId === cat.id ? 'active' : '']" :style="draft.categoryId === cat.id ? { borderColor: cat.color, background: cat.color, color: '#fff' } : {}" @click="guardSheetClick() && (draft.categoryId = cat.id)">
            <text>{{ cat.name }}</text>
          </view>
        </view>
        <template v-if="!occurrence">
          <text v-if="draft.repeatKind !== 'none'" class="permission-hint">子事项完成状态按每次出现记录，请在日程中打开本次事项勾选。</text>
          <view @touchstart.stop="beginSheetTouch" class="subtask-add" @click="guardSheetClick() && (addSubtask())"><text>＋ 添加子事项</text></view>
          <view v-for="(subtask, index) in draft.subtasks" :key="subtask.id" :id="`subtask-${subtask.id}`" :class="['subtask-row', { 'is-dragging': dragIndex === index }]">
            <view class="subtask-drag" :class="{ active: dragIndex === index }" role="button" aria-label="长按拖动排序" @touchstart="recordSubtaskTouch" @longpress="startSubtaskDrag(index)" @touchmove.stop="moveSubtaskDrag" @touchend="landSubtaskDrag" @touchcancel="cancelSubtaskDrag">⋮⋮</view>
            <button @touchstart.stop="beginSheetTouch" v-if="draft.repeatKind === 'none'" :class="['subtask-check', { done: subtask.status === 'done' }]" :aria-label="subtask.status === 'done' ? '恢复子事项' : '完成子事项'" @click="guardSheetClick() && (toggleSubtask(subtask))">{{ subtask.status === 'done' ? '✓' : '○' }}</button>
            <input @touchstart.stop="beginSheetTouch" v-model="subtask.title" :focus="focusedChild === subtask.id" @focus="focusedChild = subtask.id" @blur="flushDraft()" @confirm="addSubtask(index + 1)" placeholder="子事项" :maxlength="Math.max(120, subtask.title.length)" confirm-type="next" />
            <view @touchstart.stop="beginSheetTouch" class="subtask-order"><button :disabled="index === 0" aria-label="上移子事项" @click="guardSheetClick() && (moveSubtask(index, -1))">↑</button><button :disabled="index === draft.subtasks.length - 1" aria-label="下移子事项" @click="guardSheetClick() && (moveSubtask(index, 1))">↓</button></view>
            <button @touchstart.stop="beginSheetTouch" class="subtask-remove" aria-label="删除子事项" @click="guardSheetClick() && (removeSubtask(index))">×</button>
          </view>
        </template>
        <template v-if="occurrence">
          <text class="permission-hint">正在编辑 {{ occurrence.date }} 的当次事项；子事项名称属于整个重复系列，勾选只影响本次。</text>
          <view class="source-subtasks" v-if="draft.subtasks.length"><text class="row-label">子事项</text><view v-for="child in draft.subtasks" :key="child.id" class="source-subtask-row"><button @touchstart.stop="beginSheetTouch" :class="['subtask-check', { done: child.status === 'done' }]" :aria-label="child.status === 'done' ? '恢复子事项' : '完成子事项'" @click="guardSheetClick() && (toggleSubtask(child))">{{ child.status === 'done' ? '✓' : '○' }}</button><text class="source-subtask">{{ child.title }}</text></view></view>
        </template>
        <text class="row-label">备注</text>
        <textarea @touchstart.stop="beginSheetTouch" class="note-area" v-model="draft.notes" auto-height :maxlength="Math.max(1000, draft.notes.length)" @blur="flushDraft()" placeholder="备注：记录一些细节，未来的自己会感谢你。" />
      </scroll-view>
      <view class="sheet-footer" @touchstart="startSheetSwipe">
        <view class="save-feedback" aria-live="polite"><text :class="{ 'save-error': error }">{{ error || reminderWarning || (saving ? '正在保存…' : dirty ? '有未保存的修改' : draft.id ? '已保存' : '填写后保存') }}</text><view v-if="error" class="save-error-actions"><button @touchstart.stop="beginSheetTouch" @click="guardSheetClick() && (retryDraft())">重试</button><button @touchstart.stop="beginSheetTouch" @click="guardSheetClick() && (loaded ? discardAndClose() : requestClose())">{{ loaded ? '放弃并关闭' : '关闭' }}</button></view></view>
        <view v-if="loaded && draft.id && (occurrence || draft.repeatKind === 'none')" class="occurrence-status" @touchstart.stop="beginSheetTouch"><button :disabled="actionBusy" @click="guardSheetClick() && (changeStatus('todo'))">恢复待办</button><button :disabled="actionBusy" @click="guardSheetClick() && (changeStatus('done'))">{{ occurrence ? '完成本次' : '完成事项' }}</button><button :disabled="actionBusy" @click="guardSheetClick() && (changeStatus('failed'))">标记失败</button></view>
      </view>
      </view>
    </view>
</template>

<script setup>
import { computed, getCurrentInstance, nextTick, onBeforeUnmount, reactive, ref, watch } from 'vue'
import { onShow, onHide } from '@dcloudio/uni-app'
import { getCategories, getNewTaskDefaults, saveTask, removeTask, findTask, listChildren, getTaskSnapshot } from '../api/store'
import { diagError, diagLog } from '../utils/diagnostics.js'
import { sameData } from '../api/sync-outbox.js'
import { parseOccurrenceId, parseRepeatRule, repeatLabel } from '../utils/occurrence'
import { applyTaskTime, hasReminderTime, priorities, reminderOptions } from '../utils/task'
import { todayString } from '../utils/date'
import { reminderState, reminderSaveMessage, sendReminderTest } from '../api/reminders'
import { androidSettings, requestNotificationPermission } from '../api/android'
import { toast } from '../utils/platform'

const props = defineProps({
  visible: { type: Boolean, default: false },
  suspended: { type: Boolean, default: false },
  task: { type: Object, default: null },
  presetDate: { type: String, default: '' }
})

const emit = defineEmits(['close', 'saved'])

const categories = ref([])
const loaded = ref(false)
const repeatKinds = ['none', 'daily', 'weekly', 'monthly', 'yearly']
const permissions = ref(reminderState())
const error = ref('')
const saving = ref(false)
const actionBusy = ref(false)
const dirty = ref(false)
const reminderWarning = ref('')
let initializing = false
let revision = 0
let generation = 0
let interaction = 0
let swipeToken = 0
let swipeTimer
let dragRecoveryTimer
let newSession = false
let expectedSnapshot = null
let conflict = false
let saveTimer
let pendingSave = null
let pendingGeneration = 0
let pendingClose = null
let reminderToken = 0
let swipeBlockTimer
let closeEmitted = false
let refreshPending = false
let closingFromSwipe = false
let closingStartedAt = 0
const CLOSE_ANIM_MS = 180
const closing = ref(false)
const sheetOffset = ref(0)
const swipe = reactive({ tracking: false, active: false, startX: 0, startY: 0, lastY: 0, lastTime: 0, velocity: 0, blockClick: false })
const focusedChild = ref('')
const scrollTarget = ref('')
const instance = getCurrentInstance()
const dragIndex = ref(-1)
const dragScrollTop = ref(0)
const drag = { rows: [], bodyTop: 0, bodyBottom: 0, maxScroll: 0, startScrollTop: 0, startY: 0, y: 0, timer: null, token: 0, snapshot: [], touching: false }
const occurrence = computed(() => draft.id ? parseOccurrenceId(draft.id) : null)
const canRemind = computed(() => hasReminderTime(draft))
const permissionMessage = computed(() => !permissions.value.supported ? '仅安卓客户端支持系统提醒。' : permissions.value.error || (!permissions.value.notifications ? '已设置，需允许系统通知后才能送达。' : !permissions.value.exactAlarm ? '已设置，需允许精确闹钟后才能准时排程。' : '最多三个提醒；展示和声音受通知渠道、免打扰及省电设置影响。'))

const draft = reactive({
  id: '',
  title: '',
  categoryId: categories.value[0]?.id || '',
  plannedDate: '',
  plannedTime: null,
  plannedEndTime: null,
  scheduleKind: 'all_day',
  reminderOffsets: [],
  repeatRule: '{"kind":"none"}',
  occurrenceOverrides: '{}',
  repeatKind: 'none',
  priority: 'not_urgent_not_important',
  subtasks: [],
  notes: ''
})

const advancedRule = computed(() => {
  try {
    const rule = JSON.parse(draft.repeatRule || '{}')
    return !repeatKinds.includes(rule.kind) || Object.keys(rule).some(key => key !== 'kind') ? rule : null
  } catch { return { kind: '未知' } }
})

const advancedRuleDescription = computed(() => {
  const rule = advancedRule.value
  if (!rule) return ''
  const parts = [repeatLabel(rule.kind, rule.interval)]
  if (rule.kind !== 'every_days' && rule.interval != null) parts.push(`间隔：${rule.interval}`)
  if (rule.endMode === 'date') parts.push(`截止日期：${rule.endDate || '未设置'}`)
  else if (rule.endMode === 'count') parts.push(`重复次数：${rule.count ?? '未设置'}`)
  else if (rule.endMode === 'never') parts.push('永不结束')
  return parts.join('；')
})

async function selectRepeatKind(kind) {
  if (occurrence.value || actionBusy.value) return
  if (!advancedRule.value) { draft.repeatKind = kind; return }
  const session = generation
  const token = interaction
  const original = draft.repeatRule
  actionBusy.value = true
  try {
    const result = await new Promise(resolve => uni.showModal({
      title: '替换高级重复规则？',
      content: `将用“${repeatLabel(kind)}”替换当前完整重复规则，包括间隔、结束条件等设置。此操作不能自动恢复。`,
      confirmText: '替换', success: resolve, fail: () => resolve({ confirm: false })
    }))
    if (result.confirm && session === generation && token === interaction && props.visible && !props.suspended && !closeEmitted && draft.repeatRule === original) {
      draft.repeatRule = JSON.stringify({ kind })
      draft.repeatKind = kind
    }
  } finally { if (session === generation && token === interaction) actionBusy.value = false }
}

watch(
  () => props.visible,
  (visible) => {
    clearTimeout(saveTimer)
    generation++
    interaction++
    pendingClose = null
    closeEmitted = false
    saving.value = false
    actionBusy.value = false
    if (closingFromSwipe && !visible) {
      // 保持拖动偏移到淡出结束，避免隐藏前回弹。
      clearTimeout(swipeTimer)
      swipeToken++
      swipe.tracking = false
      swipe.active = false
    } else cancelSheetSwipe()
    cancelSubtaskDrag()
    dragScrollTop.value = 0
    loaded.value = false
    refreshPending = false
    if (!visible) return
    closing.value = false
    closingFromSwipe = false
    sheetOffset.value = 0
    clearTimeout(swipeBlockTimer)
    swipe.blockClick = false
    dirty.value = false
    revision = 0
    reminderWarning.value = ''
    error.value = ''; focusedChild.value = ''; scrollTarget.value = ''; permissions.value = reminderState()
    newSession = !props.task?.id
    expectedSnapshot = null
    conflict = false
    loadDraft()
  }
)

function loadDraft(id = props.task?.id) {
  initializing = true
  try {
    const nextCategories = getCategories()
    const snapshot = id ? getTaskSnapshot(id) : null
    const task = id ? findTask(id) : null
    if (id && (!snapshot || !task)) throw new Error('事项已在其他位置更改或删除，请关闭后重新打开')
    const defaults = id ? null : getNewTaskDefaults()
    const next = task ? {
      id,
      title: task.title || '',
      categoryId: task.categoryId ?? null,
      plannedDate: task.plannedDate || '',
      plannedTime: task.plannedTime || null,
      plannedEndTime: task.plannedEndTime || null,
      scheduleKind: task.scheduleKind || (task.plannedTime ? 'point' : 'all_day'),
      reminderOffsets: [...(task.reminderOffsets || [])],
      repeatRule: task.repeatRule || '{"kind":"none"}',
      occurrenceOverrides: task.occurrenceOverrides || '{}',
      repeatKind: parseRepeatKind(task.repeatRule),
      priority: task.priority || 'not_urgent_not_important',
      subtasks: listChildren(id).map(child => ({ ...child })),
      notes: task.notes || ''
    } : {
      id: '', title: '', categoryId: defaults.categoryId,
      plannedDate: props.presetDate || '', plannedTime: null, plannedEndTime: null,
      scheduleKind: 'all_day', reminderOffsets: [], repeatRule: '{"kind":"none"}',
      occurrenceOverrides: '{}', repeatKind: 'none', priority: defaults.priority,
      subtasks: [], notes: ''
    }
    categories.value = nextCategories
    Object.assign(draft, next)
    expectedSnapshot = snapshot
    conflict = false
    dirty.value = false
    loaded.value = true
    error.value = ''
    return true
  } catch (cause) {
    error.value = `读取事项失败：${cause.message || String(cause)}`
    return false
  } finally { initializing = false }
}

function refreshStoredDraft() {
  if (!props.visible || closeEmitted) return
  refreshPending = true
  if (props.suspended || saving.value || actionBusy.value || pendingClose || dragIndex.value >= 0 || swipe.tracking) return
  refreshPending = false
  if (!loaded.value) { loadDraft(); return }
  clearTimeout(saveTimer)
  try {
    categories.value = getCategories()
    if (!draft.id) return
    const snapshot = getTaskSnapshot(draft.id)
    if (dirty.value || conflict) {
      if (!snapshot || !sameData(snapshot, expectedSnapshot)) {
        conflict = true
        error.value = '事项已在其他位置更改或删除，当前草稿已保留，请放弃后关闭并重新打开'
      } else if (!error.value) {
        saveTimer = setTimeout(() => { void flushDraft() }, 650)
      }
      return
    }
    if (!snapshot) {
      conflict = true
      error.value = '事项已在其他位置删除，请关闭后重新打开'
      return
    }
    loadDraft(draft.id)
  } catch (cause) {
    error.value = `刷新事项失败：${cause.message || String(cause)}`
  }
}

watch(() => [saving.value, actionBusy.value, dragIndex.value, swipe.tracking], () => {
  if (refreshPending) refreshStoredDraft()
})

watch(() => props.suspended, (suspended) => {
  if (!props.visible) return
  if (!suspended) { refreshStoredDraft(); return }
  interaction++
  pendingClose = null
  actionBusy.value = false
  cancelSheetSwipe()
  cancelSubtaskDrag()
  clearTimeout(saveTimer)
  void flushDraft()
}, { flush: 'sync' })

watch(draft, () => {
  if (initializing || !props.visible) return
  revision++
  dirty.value = true
  clearTimeout(saveTimer)
  if (draft.id && !error.value) saveTimer = setTimeout(() => { void flushDraft() }, 650)
}, { deep: true, flush: 'sync' })

function parseRepeatKind(repeatRule) {
  try {
    const rule = JSON.parse(repeatRule || '{}')
    return rule.kind || 'none'
  } catch {
    return 'none'
  }
}

function onDateChange(event) {
  setTime({ plannedDate: event.detail.value })
}

function beginSheetTouch() {
  if (!swipe.tracking) {
    clearTimeout(swipeBlockTimer)
    swipe.blockClick = false
  }
}

function guardSheetClick() {
  const allowed = props.visible && !props.suspended && !swipe.blockClick
  diagLog('guard', `v=${props.visible} s=${props.suspended} block=${swipe.blockClick} => ${allowed}`)
  return allowed
}

function armSwipeRecovery() {
  const token = swipeToken
  clearTimeout(swipeTimer)
  swipeTimer = setTimeout(() => { if (token === swipeToken) cancelSheetSwipe() }, 4000)
}

function startSheetSwipe(event, inBody = false) {
  if (props.suspended) return
  beginSheetTouch()
  if (swipe.tracking) cancelSheetSwipe()
  if (event.touches?.length !== 1) { cancelSheetSwipe(); return }
  if (actionBusy.value || pendingClose || dragIndex.value >= 0 || drag.touching || (inBody && dragScrollTop.value > 0)) return
  const touch = event.touches[0]
  swipe.tracking = true
  swipe.active = false
  swipe.startX = touch.clientX
  swipe.startY = swipe.lastY = touch.clientY
  swipe.lastTime = Date.now()
  swipe.velocity = 0
  swipeToken++
  armSwipeRecovery()
}

function moveSheetSwipe(event) {
  if (!swipe.tracking) return
  armSwipeRecovery()
  if (event.touches?.length !== 1) { cancelSheetSwipe(); return }
  const touch = event.touches[0]
  const dx = touch.clientX - swipe.startX
  const dy = touch.clientY - swipe.startY
  if (!swipe.active && (dy < -8 || Math.abs(dx) > Math.max(12, dy))) { cancelSheetSwipe(); return }
  if (!swipe.active && dy > 8) { clearTimeout(swipeBlockTimer); swipe.active = true; swipe.blockClick = true }
  if (!swipe.active) return
  event.preventDefault?.()
  const now = Date.now()
  const elapsed = now - swipe.lastTime
  if (elapsed > 0) swipe.velocity = (touch.clientY - swipe.lastY) / elapsed
  swipe.lastY = touch.clientY
  swipe.lastTime = now
  sheetOffset.value = Math.max(0, dy)
}

async function endSheetSwipe(event) {
  if (!swipe.tracking) return
  if (event.touches?.length) { cancelSheetSwipe(); return }
  const token = ++swipeToken
  clearTimeout(swipeTimer)
  const active = swipe.active
  const shouldClose = active && (sheetOffset.value >= 110 || (sheetOffset.value >= 35 && swipe.velocity >= 0.6 && Date.now() - swipe.lastTime < 120))
  swipe.tracking = false
  swipe.active = false
  if (active) {
    releaseSwipeBlock()
    event.preventDefault?.()
  }
  if (shouldClose) {
    const session = generation
    closing.value = true
    closingFromSwipe = true
    closingStartedAt = Date.now()
    const closed = await requestClose()
    if (!closed) {
      closing.value = false
      closingFromSwipe = false
      if (session === generation && token === swipeToken) sheetOffset.value = 0
    }
  } else sheetOffset.value = 0
}

async function waitCloseAnimation() {
  if (!closingFromSwipe) return
  const remain = CLOSE_ANIM_MS - (Date.now() - closingStartedAt)
  if (remain > 0) await new Promise(resolve => setTimeout(resolve, remain))
}

function cancelSheetSwipe() {
  swipeToken++
  clearTimeout(swipeTimer)
  if (swipe.active) releaseSwipeBlock()
  swipe.tracking = false
  swipe.active = false
  sheetOffset.value = 0
}

function releaseSwipeBlock() {
  clearTimeout(swipeBlockTimer)
  swipeBlockTimer = setTimeout(() => { swipe.blockClick = false }, 600)
}

async function addSubtask(index = draft.subtasks.length) {
  const child = { id: `new-${Date.now()}-${Math.random().toString(36).slice(2, 8)}`, title: '', status: 'todo' }
  draft.subtasks.splice(index, 0, child)
  focusedChild.value = ''; scrollTarget.value = ''
  await nextTick()
  focusedChild.value = child.id
  scrollTarget.value = `subtask-${child.id}`
}

function removeSubtask(index) {
  draft.subtasks.splice(index, 1)
}

function moveSubtask(index, offset) {
  const target = index + offset
  if (target < 0 || target >= draft.subtasks.length) return
  const children = [...draft.subtasks]
  ;[children[index], children[target]] = [children[target], children[index]]
  draft.subtasks = children
}

function moveSubtaskTo(from, to) {
  if (from === to || from < 0 || to < 0 || from >= draft.subtasks.length || to >= draft.subtasks.length) return
  const children = [...draft.subtasks]
  const [moved] = children.splice(from, 1)
  children.splice(to, 0, moved)
  draft.subtasks = children
}

function armDragRecovery() {
  const token = drag.token
  clearTimeout(dragRecoveryTimer)
  dragRecoveryTimer = setTimeout(() => { if (token === drag.token) cancelSubtaskDrag() }, 4000)
}

function recordSubtaskTouch(event) {
  if (props.suspended) return
  if (drag.touching) cancelSubtaskDrag()
  const touch = event.touches?.[0]
  if (!touch || dragIndex.value >= 0) return
  drag.touching = true
  drag.startY = touch.clientY
  drag.y = touch.clientY
  armDragRecovery()
}

function startSubtaskDrag(index) {
  if (!drag.touching || dragIndex.value >= 0 || actionBusy.value) return
  // 长按前手指已明显移动时按滚动处理，不启动拖动
  if (Math.abs(drag.y - drag.startY) > 12) return
  if (typeof uni === 'undefined' || typeof uni.createSelectorQuery !== 'function') return
  const token = ++drag.token
  armDragRecovery()
  const query = uni.createSelectorQuery().in(instance?.proxy)
  query.select('.sheet-body').boundingClientRect()
  query.select('.sheet-body').scrollOffset()
  query.selectAll('.subtask-row').boundingClientRect()
  query.exec((result) => {
    if (token !== drag.token || !drag.touching || !props.visible || dragIndex.value >= 0) return
    const [body, offset, rows] = result || []
    if (!body || !Array.isArray(rows) || rows.length < 2) return
    drag.rows = rows.map(row => ({ top: row.top, bottom: row.bottom }))
    drag.bodyTop = body.top
    drag.bodyBottom = body.bottom
    drag.maxScroll = Math.max(0, (offset?.scrollHeight || body.height) - body.height)
    drag.startScrollTop = offset?.scrollTop || 0
    dragScrollTop.value = drag.startScrollTop
    drag.snapshot = draft.subtasks.map(item => item.id)
    dragIndex.value = index
    drag.timer = setInterval(autoScrollSubtasks, 30)
    uni.hideKeyboard?.()
  })
}

function moveSubtaskDrag(event) {
  const touch = event.touches?.[0]
  if (!touch || !drag.touching) return
  armDragRecovery()
  drag.y = touch.clientY
  if (dragIndex.value < 0) return
  event.preventDefault?.()
  updateDragIndex()
}

function updateDragIndex() {
  if (dragIndex.value < 0 || !drag.rows.length) return
  const shift = dragScrollTop.value - drag.startScrollTop
  let target = drag.rows.length - 1
  for (let index = 0; index < drag.rows.length; index++) {
    const row = drag.rows[index]
    if (drag.y < row.top - shift + (row.bottom - row.top) / 2) { target = index; break }
  }
  if (target === dragIndex.value) return
  moveSubtaskTo(dragIndex.value, target)
  dragIndex.value = target
}

function autoScrollSubtasks() {
  if (dragIndex.value < 0) return
  const edge = 44
  let delta = 0
  if (drag.y < drag.bodyTop + edge) delta = -Math.min(8, Math.ceil((drag.bodyTop + edge - drag.y) / 4))
  else if (drag.y > drag.bodyBottom - edge) delta = Math.min(8, Math.ceil((drag.y - (drag.bodyBottom - edge)) / 4))
  if (!delta) return
  const next = Math.max(0, Math.min(drag.maxScroll, dragScrollTop.value + delta))
  if (next === dragScrollTop.value) return
  dragScrollTop.value = next
  updateDragIndex()
}

function onSubtaskScroll(event) {
  if (dragIndex.value >= 0) return
  const top = event.detail?.scrollTop
  if (typeof top === 'number' && top !== dragScrollTop.value) dragScrollTop.value = top
}

function landSubtaskDrag() {
  const active = dragIndex.value >= 0
  // 抬手也要使尚未返回的测量失效，避免旧回调启动拖动。
  stopSubtaskDrag()
  if (active) void flushDraft()
}

function cancelSubtaskDrag() {
  if (dragIndex.value >= 0) {
    const order = new Map(drag.snapshot.map((id, index) => [id, index]))
    draft.subtasks = [...draft.subtasks].sort((a, b) => (order.get(a.id) ?? Number.MAX_SAFE_INTEGER) - (order.get(b.id) ?? Number.MAX_SAFE_INTEGER))
  }
  stopSubtaskDrag()
}

function stopSubtaskDrag() {
  drag.touching = false
  drag.token++
  clearTimeout(dragRecoveryTimer)
  clearInterval(drag.timer)
  drag.timer = null
  drag.rows = []
  drag.snapshot = []
  dragIndex.value = -1
}

function toggleSubtask(child) {
  child.status = child.status === 'done' ? 'todo' : 'done'
  void flushDraft()
}

function taskInput() {
  const rule = parseRepeatRule(draft.repeatRule)
  return {
    ...(draft.id ? { id: draft.id } : {}),
    title: draft.title.trim(),
    categoryId: draft.categoryId || null,
    plannedDate: draft.plannedDate || null,
    plannedTime: draft.plannedTime,
    plannedEndTime: draft.plannedEndTime,
    scheduleKind: draft.scheduleKind,
    priority: draft.priority,
    repeatRule: draft.repeatKind === rule.kind ? draft.repeatRule : JSON.stringify({ kind: draft.repeatKind }),
    occurrenceOverrides: draft.occurrenceOverrides,
    reminderOffsets: [...draft.reminderOffsets],
    parentTaskId: null,
    notes: draft.notes
  }
}

async function updateReminders(session, promise) {
  const token = ++reminderToken
  const needsReminder = canRemind.value && draft.reminderOffsets.length > 0
  let result
  try { result = await promise }
  catch (cause) { result = { error: cause?.message || String(cause) } }
  if (token !== reminderToken) return
  const warning = reminderSaveMessage(result, needsReminder)
  if (session === generation && props.visible && !closeEmitted) reminderWarning.value = warning
  else if (warning) toast(warning)
}

async function drainDraft(session) {
  saving.value = true
  try {
    while (props.visible && session === generation && dirty.value) {
      if (!draft.title.trim()) { error.value = '请先填写事项名称'; return false }
      const version = revision
      const options = { rememberDefaults: newSession }
      if (draft.id) options.expectedSnapshot = expectedSnapshot
      let saved = saveTask(taskInput(), draft.subtasks.map(child => ({ ...child })), options)
      if (saved && typeof saved.then === 'function') saved = await saved
      if (session !== generation) return false
      expectedSnapshot = saved.taskSnapshot
      conflict = false
      initializing = true
      draft.id = occurrence.value ? draft.id : saved.id
      initializing = false
      if (revision === version) dirty.value = false
      error.value = ''
      emit('saved', saved)
      void updateReminders(session, saved.reminderPromise)
    }
    return session === generation
  } catch (cause) {
    diagError('drainDraft', cause)
    if (session === generation) {
      conflict = cause.code === 'TASK_CONFLICT'
      error.value = cause.message || String(cause)
    }
    return false
  } finally {
    if (session === generation) saving.value = false
  }
}

function retryDraft() {
  if (!loaded.value) return loadDraft()
  if (conflict) { refreshStoredDraft(); return false }
  return dirty.value ? flushDraft(true) : refreshStoredDraft()
}

async function flushDraft(required = false) {
  clearTimeout(saveTimer)
  if (!props.visible || initializing || !loaded.value || conflict) return false
  if (pendingSave) {
    const current = generation
    const previous = pendingGeneration
    const result = await pendingSave
    if (current !== generation) return false
    return previous !== current || (result && dirty.value) ? flushDraft(required) : result
  }
  if (!draft.title.trim()) {
    if (required || draft.id) error.value = '请先填写事项名称'
    return false
  }
  if (!dirty.value) return true
  const session = generation
  pendingGeneration = session
  const operation = drainDraft(session)
  pendingSave = operation
  try {
    const result = await operation
    if (pendingSave === operation) pendingSave = null
    if (session !== generation || !result) return false
    return dirty.value ? flushDraft(required) : true
  } finally { if (pendingSave === operation) pendingSave = null }
}

function requestClose() {
  diagLog('requestClose', `s=${props.suspended} busy=${actionBusy.value} emitted=${closeEmitted} dirty=${dirty.value} id=${draft.id}`)
  if (props.suspended || actionBusy.value || closeEmitted) return Promise.resolve(false)
  return finishClose()
}

async function confirmDiscard(session, token = interaction) {
  const version = revision
  const result = await new Promise(resolve => uni.showModal({
    title: '放弃未保存的修改？',
    content: '当前草稿将被丢弃，本机已保存的内容不会更改。确定放弃并关闭吗？',
    success: resolve,
    fail: () => resolve({ confirm: false })
  }))
  if (!result.confirm || session !== generation || token !== interaction || props.suspended || revision !== version || !props.visible || closeEmitted) return false
  clearTimeout(saveTimer)
  dirty.value = false
  closeEmitted = true
  emit('close')
  return true
}

function discardAndClose() {
  if (props.suspended || actionBusy.value || closeEmitted) return Promise.resolve(false)
  if (pendingClose) return pendingClose
  const operation = confirmDiscard(generation)
  pendingClose = operation
  void operation.finally(() => {
    if (pendingClose === operation) pendingClose = null
    if (refreshPending) refreshStoredDraft()
  })
  return operation
}

function finishClose() {
  if (pendingClose) return pendingClose
  const session = generation
  const token = interaction
  const operation = (async () => {
    cancelSubtaskDrag()
    if (!loaded.value) {
      await waitCloseAnimation()
      closeEmitted = true
      emit('close')
      return true
    }
    if (conflict) return confirmDiscard(session, token)
    if ((draft.id || dirty.value) && !draft.title.trim()) {
      const version = revision
      const result = await new Promise(resolve => uni.showModal({
        title: '放弃未保存的修改？',
        content: '事项名称不能为空，当前修改无法保存。放弃修改并关闭吗？已保存的内容会保留。',
        success: resolve,
        fail: () => resolve({ confirm: false })
      }))
      if (session !== generation || token !== interaction || props.suspended || revision !== version || !props.visible) return false
      if (!result.confirm) { error.value = '请先填写事项名称'; return false }
      dirty.value = false
      await waitCloseAnimation()
      closeEmitted = true
      emit('close')
      return true
    }
    if (draft.id || dirty.value) {
      do {
        if (!await flushDraft(true) || session !== generation || token !== interaction || props.suspended || !props.visible) return false
      } while (dirty.value)
    }
    if (session !== generation || token !== interaction || props.suspended || !props.visible) return false
    if (reminderWarning.value) toast(reminderWarning.value)
    await waitCloseAnimation()
    closeEmitted = true
    diagLog('finishClose', 'emit close')
    emit('close')
    return true
  })()
  pendingClose = operation
  void operation.finally(() => {
    if (pendingClose === operation) pendingClose = null
    if (refreshPending) refreshStoredDraft()
  })
  return operation
}

async function save() {
  if (props.suspended || actionBusy.value || conflict || !loaded.value || closeEmitted) return
  if (!draft.title.trim()) { error.value = '请先填写事项名称'; return }
  await requestClose()
}

async function remove() {
  if (props.suspended || actionBusy.value || !loaded.value || closeEmitted || conflict) return
  actionBusy.value = true
  clearTimeout(saveTimer)
  const session = generation
  const token = interaction
  try {
    const result = await new Promise(resolve => uni.showModal({
      title: '删除事项',
      content: (occurrence.value ? '确定删除本次事项吗？' : '确定删除该事项及其子事项吗？') + (dirty.value ? '未保存的草稿也将被放弃。' : ''),
      success: resolve,
      fail: () => resolve({ confirm: false })
    }))
    if (!result.confirm || session !== generation || token !== interaction || props.suspended) return
    if (pendingSave) await pendingSave
    if (session !== generation || token !== interaction || props.suspended) return
    removeTask(draft.id, { expectedSnapshot })
    dirty.value = false
    closeEmitted = true
    toast('已删除')
    emit('saved', null)
    emit('close')
  } catch (cause) {
    if (session === generation) { conflict = cause.code === 'TASK_CONFLICT'; error.value = cause.message || String(cause) }
  } finally { if (session === generation && token === interaction) actionBusy.value = false }
}

function setTime(patch) {
  const next = { ...patch }
  if (next.scheduleKind && next.scheduleKind !== 'all_day') {
    if (!draft.plannedDate) next.plannedDate = todayString()
    if (!draft.plannedTime) next.plannedTime = '09:00'
    if (next.scheduleKind === 'range' && !draft.plannedEndTime) {
      const start = draft.plannedTime || next.plannedTime
      next.plannedEndTime = start < '23:00' ? `${String(Number(start.slice(0, 2)) + 1).padStart(2, '0')}:${start.slice(3)}` : start < '23:59' ? '23:59' : null
    }
  }
  applyTaskTime(draft, next)
}
function toggleOffset(value) {
  if (draft.reminderOffsets.includes(value)) draft.reminderOffsets = draft.reminderOffsets.filter(offset => offset !== value)
  else if (draft.reminderOffsets.length < 3) draft.reminderOffsets = [...draft.reminderOffsets, value].sort((a, b) => a - b)
  else toast('最多选择三个提醒')
}
async function allowNotifications() { await requestNotificationPermission(); permissions.value = reminderState(); if (!permissions.value.notifications) androidSettings('notifications') }
function testReminder() { try { sendReminderTest(); toast('测试通知已提交，请查看通知栏') } catch (cause) { error.value = cause.message || String(cause) } }
async function changeStatus(status) {
  if (props.suspended || actionBusy.value || !loaded.value || closeEmitted || conflict) return
  actionBusy.value = true
  const session = generation
  const token = interaction
  try {
    if (!await flushDraft(true) || session !== generation || token !== interaction || props.suspended || !props.visible) return
    if (status === 'done' && draft.subtasks.filter(child => child.title.trim()).length >= 2) {
      const result = await new Promise(resolve => uni.showModal({
        title: occurrence.value ? '完成本次及全部子事项？' : '完成全部子事项？',
        content: occurrence.value ? '确认后将同时完成本次事项及本次全部子事项。' : '确认后将同时完成该事项及全部子事项。',
        success: resolve,
        fail: () => resolve({ confirm: false })
      }))
      if (!result.confirm || session !== generation || token !== interaction || props.suspended) return
    }
    const version = revision
    const saved = saveTask(taskInput(), draft.subtasks.map(child => ({ ...child })), { status, ...(occurrence.value && status !== 'failed' ? { cascadeChildren: true } : {}), rememberDefaults: newSession, expectedSnapshot })
    expectedSnapshot = saved.taskSnapshot
    conflict = false
    if (revision === version) dirty.value = false
    error.value = ''
    emit('saved', saved)
    void updateReminders(session, saved.reminderPromise)
    if (session === generation) await finishClose()
  } catch (cause) {
    if (session === generation) { conflict = cause.code === 'TASK_CONFLICT'; error.value = cause.message || String(cause) }
  } finally { if (session === generation && token === interaction) actionBusy.value = false }
}

function refreshPermissions() { if (props.visible) permissions.value = reminderState() }
function saveOnHide() { cancelSheetSwipe(); cancelSubtaskDrag(); if (props.visible && !props.suspended) void flushDraft() }
function saveOnVisibilityChange() {
  // #ifdef H5
  if (document.visibilityState === 'hidden') saveOnHide()
  // #endif
}
onShow(refreshPermissions)
onShow(refreshStoredDraft)
onHide(saveOnHide)
uni.$on('store-refresh', refreshStoredDraft)
uni.$on('reminder-permissions', refreshPermissions)
onBeforeUnmount(() => {
  clearTimeout(saveTimer)
  clearTimeout(swipeBlockTimer)
  clearTimeout(swipeTimer)
  swipeToken++
  stopSubtaskDrag()
  generation++
  uni.$off('store-refresh', refreshStoredDraft)
  uni.$off('reminder-permissions', refreshPermissions)
})
// #ifdef H5
if (typeof window !== 'undefined') {
  window.addEventListener('focus', refreshPermissions)
  window.addEventListener('blur', saveOnHide)
  document.addEventListener('visibilitychange', saveOnVisibilityChange)
}
onBeforeUnmount(() => {
  window.removeEventListener('focus', refreshPermissions)
  window.removeEventListener('blur', saveOnHide)
  document.removeEventListener('visibilitychange', saveOnVisibilityChange)
})
// #endif
defineExpose({ requestClose, flushDraft })
</script>

<style scoped>
.sheet-body.is-busy { pointer-events: none; }
.source-subtasks { margin: 16rpx 0; }
.source-subtask-row { display: flex; align-items: center; gap: 12rpx; }
.source-subtask { flex: 1; display: block; padding: 12rpx 0; font-size: 26rpx; color: var(--muted); overflow-wrap: anywhere; }
.sheet-footer { flex: 0 0 auto; padding: 16rpx 32rpx 12rpx; border-top: 2rpx solid #e7eef7; background: #f8fbff; }
.save-feedback { display: flex; align-items: center; justify-content: space-between; min-height: 36rpx; color: var(--muted); font-size: 23rpx; overflow-wrap: anywhere; }
.save-feedback .save-error { margin: 0; }
.save-error-actions { display: flex; flex-shrink: 0; }
.save-feedback button { flex-shrink: 0; margin: 0 0 0 16rpx; padding: 0 20rpx; font-size: 24rpx; color: var(--blue); }
.subtask-check { flex: 0 0 52rpx; width: 52rpx; margin: 0; padding: 0; background: transparent; color: var(--green); line-height: 64rpx; font-size: 34rpx; }
.subtask-check.done { color: var(--green); }
.subtask-order { display: flex; gap: 4rpx; }
.subtask-order button { margin: 0; padding: 0; width: 48rpx; line-height: 64rpx; font-size: 28rpx; color: var(--blue); background: #f1f7ff; }
.subtask-order button[disabled] { opacity: .35; }
.subtask-remove { flex-shrink: 0; margin: 0; padding: 0; line-height: 44rpx; }
.subtask-row button::after, .save-feedback button::after { border: 0; }
.time-types .option-chip, .permission-actions button { margin: 0; }
.option-grid button { margin: 0; line-height: 1.5; }
.option-chip::after, .clear-time::after, .permission-actions button::after { border: 0; }
.clear-time { background: transparent; font-size: 24rpx; color: #929daa; margin: 8rpx 0; text-align: right; }
.permission-hint, .save-error { display: block; font-size: 24rpx; line-height: 1.7; color: #929daa; margin: 12rpx 0 20rpx; }
.save-error { color: var(--danger); }
.permission-actions, .occurrence-status { display: flex; flex-wrap: wrap; gap: 12rpx; margin-bottom: 20rpx; }
.permission-actions button, .occurrence-status button { flex: 1 1 auto; margin: 0; border-radius: 16rpx; font-size: 23rpx; color: #277ac4; background: #eaf4ff; padding: 8rpx 16rpx; }
.occurrence-status button:nth-child(2) { background: #176ab7; color: #fff; font-weight: 600; }
.occurrence-status button:nth-child(3) { background: #fff0ef; color: #9f4245; }
.occurrence-status button::after { border: 0; }
.occurrence-status button[disabled] { opacity: .45; }
.save-feedback { color: #647b93; }
.save-feedback .save-error { color: var(--danger); }
.header-actions { display: flex; align-items: center; min-width: 144rpx; gap: 12rpx; }
.sheet-close { width: 60rpx; height: 60rpx; margin: 0; padding: 0; border-radius: 50%; background: #eef5fc; color: #55728e; font-size: 40rpx; line-height: 56rpx; }
.sheet-close::after { border: 0; }
.sheet-layer {
  position: fixed;
  z-index: 1000;
  inset: 0;
  display: flex;
  align-items: flex-end;
  background: rgba(30, 44, 61, 0.45);
  animation: sheet-layer-in 0.2s ease-out;
}

@keyframes sheet-layer-in {
  from { opacity: 0; }
  to { opacity: 1; }
}

.sheet-layer.is-closing { animation: sheet-layer-out 0.18s ease-in forwards; }
.sheet-layer.is-closing .sheet { animation: sheet-sheet-out 0.18s ease-in forwards; }

@keyframes sheet-layer-out {
  to { opacity: 0; }
}

@keyframes sheet-sheet-out {
  to { transform: translateY(100%); }
}

.sheet {
  display: flex;
  flex-direction: column;
  width: 100%;
  height: 88vh;
  max-height: 88vh;
  box-sizing: border-box;
  overflow: hidden;
  border-radius: 32rpx 32rpx 0 0;
  background: var(--panel);
  padding-bottom: env(safe-area-inset-bottom);
  transform: translateY(var(--sheet-offset, 0px));
  transition: transform 0.28s ease;
  box-shadow: 0 -12rpx 48rpx rgba(34, 74, 115, .12);
}

.sheet.is-swiping { transition: none; }

.sheet-header {
  position: relative;
  display: flex;
  align-items: center;
  justify-content: space-between;
  min-height: 104rpx;
  padding: 0 24rpx;
  border-bottom: 2rpx solid #e7eef7;
  background: #fbfdff;
  flex: 0 0 auto;
}

.sheet-grab {
  position: absolute;
  top: 8rpx;
  left: 50%;
  width: 64rpx;
  height: 6rpx;
  border-radius: 999rpx;
  background: #bacbdb;
  transform: translateX(-50%);
}

.sheet-title {
  font-size: 32rpx;
  font-weight: 600;
}

.sheet-save {
  min-width: 144rpx;
  color: var(--blue);
  font-size: 30rpx;
  font-weight: 600;
  text-align: right;
}

.sheet-delete {
  min-width: 64rpx;
  color: var(--danger);
  font-size: 28rpx;
}

.sheet-delete.spacer {
  opacity: 0;
}

.sheet-body {
  flex: 1;
  box-sizing: border-box;
  width: 100%;
  padding: 0 32rpx 40rpx;
  min-height: 0;
}

.title-input {
  width: 100%;
  height: 100rpx;
  border-bottom: 2rpx solid var(--line);
  color: #292b2f;
  font-size: 34rpx;
  font-weight: 600;
}

.sheet-row {
  display: flex;
  align-items: center;
  justify-content: space-between;
  padding: 30rpx 0 16rpx;
  border-bottom: 2rpx solid var(--line);
}

.row-label {
  color: #536b83;
  font-size: 28rpx;
  font-weight: 600;
}

.row-value {
  color: #4d5156;
  font-size: 28rpx;
}

.option-grid {
  display: flex;
  flex-wrap: wrap;
  gap: 16rpx;
  padding: 20rpx 0 8rpx;
}

.option-chip {
  padding: 14rpx 28rpx;
  border: 2rpx solid #dce8f5;
  border-radius: 999rpx;
  background: #f7faff;
  color: #526b84;
  font-size: 26rpx;
}

.option-chip.active {
  border-color: var(--blue);
  background: var(--blue);
  color: #fff;
}

.subtask-add {
  padding: 30rpx 0;
  border-top: 2rpx solid var(--line);
  border-bottom: 2rpx solid var(--line);
  color: var(--green);
  font-size: 28rpx;
}

.subtask-row {
  display: flex;
  align-items: center;
  gap: 12rpx;
  padding: 12rpx 0;
}

.subtask-row.is-dragging {
  background: #eef4fb;
}

.subtask-drag {
  display: flex;
  flex: 0 0 40rpx;
  align-items: center;
  justify-content: center;
  width: 40rpx;
  height: 64rpx;
  color: #b3bdc8;
  font-size: 24rpx;
  letter-spacing: -4rpx;
  user-select: none;
}

.subtask-drag.active {
  color: var(--blue);
}

.subtask-row input {
  flex: 1;
  min-width: 0;
  height: 68rpx;
  border-bottom: 2rpx solid #edf0f2;
  font-size: 28rpx;
}

.subtask-remove {
  display: flex;
  align-items: center;
  justify-content: center;
  width: 44rpx;
  height: 44rpx;
  border-radius: 50%;
  background: #f1f3f4;
  color: #9da5ad;
  font-size: 26rpx;
}

.note-area {
  width: 100%;
  min-height: 160rpx;
  margin-top: 20rpx;
  padding: 20rpx 0;
  color: #3d4a58;
  font-size: 28rpx;
  line-height: 1.7;
}
</style>
