<template>
  <main :class="['app-shell', { 'sidebar-collapsed': sidebarCompact }]" data-sidebar-skin="mountain-night">
    <section v-if="booting" class="loading-screen"><span class="loading-mark"></span><p>正在打开岁岁时光</p></section>

    <section v-else-if="!session" class="auth-screen">
      <div class="auth-art" aria-hidden="true"><div class="auth-orbit orbit-one"></div><div class="auth-orbit orbit-two"></div><div class="auth-clock">◷</div></div>
      <form class="auth-panel" @submit.prevent="submitAuth">
        <div class="brand-lockup"><img src="./assets/brand/sui-time-icon.svg" alt="岁岁时光" /><div><span>岁岁时光</span><small>把日子安排在心里</small></div></div>
        <div class="auth-copy"><p>{{ bootState?.needsSetup ? '首次使用' : '欢迎回来' }}</p><h1>{{ bootState?.needsSetup ? '创建本机账号' : '登录你的时光' }}</h1></div>
        <label>用户名<input v-model.trim="authForm.username" maxlength="24" autocomplete="username" placeholder="输入用户名" /></label>
        <label>密码<input v-model="authForm.password" type="password" minlength="6" autocomplete="current-password" placeholder="至少 6 位" /></label>
        <button class="primary-button auth-submit" :disabled="submitting"><span>{{ submitting ? '正在处理' : bootState?.needsSetup ? '创建并开始记录' : '进入岁岁时光' }}</span><ArrowRight :size="18" /></button>
        <p v-if="authError" class="form-error">{{ authError }}</p>
      </form>
    </section>

    <template v-else>
      <aside id="app-sidebar" class="sidebar" @pointerover="showSidebarTooltip" @pointerout="leaveSidebarTooltip" @focusin="showSidebarTooltip" @focusout="leaveSidebarTooltip" @click.capture="closeSidebarTooltip">
        <div class="sidebar-top">
          <button ref="brandMenuTrigger" class="brand-menu-trigger" type="button" :aria-expanded="brandMenuOpen" aria-label="账户与应用设置" data-sidebar-label="账户与应用设置" :title="sidebarCompact ? undefined : '账户与应用设置'" @click="toggleBrandMenu"><img src="./assets/brand/sui-time-icon.svg" alt="" /></button>
          <span class="sidebar-brand-title">岁岁时光</span>
          <div class="sidebar-notifications" data-sidebar-label="通知"><AppNotificationCenter ref="notificationCenter" :compact="sidebarCompact" /></div>
          <button class="icon-button sidebar-refresh" type="button" aria-label="回到今天并同步数据" data-sidebar-label="回到今天并同步数据" :title="sidebarCompact ? undefined : '回到今天并同步数据'" :disabled="sidebarRefreshing" :aria-busy="sidebarRefreshing" @click="refreshAndSync"><RefreshCw :size="16" :class="{ spinning: sidebarRefreshing }" /></button>
        </div>
        <nav aria-label="主导航">
          <p class="nav-group-title">事项</p>
          <button :class="['nav-item', { active: currentView === 'all' }]" aria-label="全部事项" :aria-current="currentView === 'all' ? 'page' : undefined" data-sidebar-label="全部事项" @click="currentView = 'all'"><LayoutGrid :size="18" /><span class="nav-item-label">全部事项</span></button>
          <p class="nav-group-title planning-title">规划</p>
          <button :class="['nav-item', { active: currentView === 'week' }]" aria-label="我的一周" :aria-current="currentView === 'week' ? 'page' : undefined" data-sidebar-label="我的一周" @click="currentView = 'week'"><span class="nav-period-icon nav-period-icon-week" aria-hidden="true"><span>周</span></span><span class="nav-item-label">我的一周</span></button>
          <button :class="['nav-item', { active: currentView === 'month' }]" aria-label="我的一月" :aria-current="currentView === 'month' ? 'page' : undefined" data-sidebar-label="我的一月" @click="currentView = 'month'"><span class="nav-period-icon nav-period-icon-month" aria-hidden="true"><span>月</span></span><span class="nav-item-label">我的一月</span></button>
          <p class="nav-group-title planning-title">基础管理</p>
          <button :class="['nav-item', { active: currentView === 'categories' }]" aria-label="分类管理" :aria-current="currentView === 'categories' ? 'page' : undefined" data-sidebar-label="分类管理" @click="currentView = 'categories'"><CategoryIcon :size="18" /><span class="nav-item-label">分类管理</span></button>
          <button :class="['nav-item', { active: currentView === 'anniversaries' }]" aria-label="纪念日" :aria-current="currentView === 'anniversaries' ? 'page' : undefined" data-sidebar-label="纪念日" @click="currentView = 'anniversaries'"><CalendarHeart :size="21" aria-hidden="true" /><span class="nav-item-label">纪念日</span></button>
        </nav>
      </aside>
      <button class="sidebar-toggle" type="button" :aria-label="sidebarCompact ? '展开菜单' : '收起菜单'" :title="sidebarCompact ? '展开菜单' : '收起菜单'" :aria-expanded="!sidebarCompact" aria-controls="app-sidebar" @click="toggleSidebar"><span class="sidebar-toggle-handle"><ChevronRight v-if="sidebarCompact" :size="14" /><ChevronLeft v-else :size="14" /></span></button>

      <Teleport to="body">
        <Transition name="popover">
          <section v-if="brandMenuOpen" ref="brandMenu" class="brand-menu sidebar-account-menu" :style="brandMenuStyle" aria-label="账户与应用设置" @keydown.esc.stop="brandMenuOpen = false; brandMenuTrigger?.focus()">
            <div class="brand-menu-profile"><span class="avatar">{{ session.displayName.slice(0, 1) }}</span><div><strong>{{ session.displayName }}</strong><small>本地时光簿</small></div></div>
            <div class="brand-menu-list"><button type="button" @click="openBrandMenuView('sync')"><RefreshCw :size="16" />账号与同步</button><button type="button" @click="openBrandMenuView('categories')"><CategoryIcon :size="16" />分类管理</button><button type="button" @click="openBrandMenuView('about')"><Info :size="16" />关于岁岁时光</button></div>
            <button class="brand-menu-logout" type="button" @click="handleLogout"><LogOut :size="16" />退出登录</button>
          </section>
        </Transition>
        <div v-if="sidebarTooltip" id="sidebar-tooltip" class="sidebar-tooltip" role="tooltip" :style="sidebarTooltipStyle">{{ sidebarTooltip }}</div>
      </Teleport>

      <section class="workspace">
        <header class="topbar">
          <div class="topbar-title"><p v-if="viewMeta.subtitle">{{ viewMeta.subtitle }}</p><h1>{{ viewMeta.title }}</h1></div>
          <div class="topbar-actions">
            <template v-if="['all', 'week', 'month'].includes(currentView)">
              <button class="text-icon-button" :disabled="savingShowCompleted" @click="handleShowCompleted"><component :is="showCompleted ? EyeOff : Eye" :size="17" />{{ showCompleted ? '隐藏已完成/已失败' : '显示已完成/已失败' }}</button>
            </template>
          </div>
        </header>

        <section v-if="currentView === 'all'" class="page all-page">
          <div class="toolbar">
            <label class="search-box"><Search :size="18" /><input v-model="search" placeholder="搜索事项或备注" /></label>
            <span class="date-filter">从<DatePickerField v-model="rangeStart" aria-label="开始日期" clearable /></span>
            <span class="date-filter">至<DatePickerField v-model="rangeEnd" aria-label="结束日期" clearable /></span>
            <button class="icon-button bordered" title="清除筛选" @click="clearFilters"><RotateCcw :size="17" /></button>
          </div>
          <div class="board-scroll">
            <div class="task-board">
              <section v-for="group in taskGroups" :key="group.id" class="task-column">
                <header class="column-heading"><span class="color-dot" :style="{ backgroundColor: group.color }"></span><strong>{{ group.name }}</strong><small>{{ group.tasks.length }}</small><button class="icon-button ghost add-small" title="在此分类新增事项" @click="openTaskModal(group.id)"><Plus :size="17" /></button></header>
                <div class="task-list" @dragover.prevent @drop="dropOnGroup(group.id)">
                  <button v-for="item in group.tasks" :key="item.id" :class="['task-card', `status-${item.status}`]" :style="{ '--task-color': item.categoryColor || '#8b98a8' }" draggable="true" @dragstart="draggedTaskId = item.id" @click="openTaskModal(undefined, item)">
                    <span v-if="isRepeatingTask(item)" class="task-check task-repeat" title="重复事项，请在周或月视图中更新单次状态"><CircleDot :size="16" /></span>
                    <span v-else :class="['task-check', item.status]" @click.stop="toggleItem(item)"><Check v-if="item.status === 'done'" :size="13" /><X v-else-if="item.status === 'failed'" :size="13" /></span>
                    <span class="task-copy"><strong>{{ item.title }}</strong><small>{{ taskSummary(item) }}</small></span>
                    <ChevronRight :size="16" class="task-arrow" />
                  </button>
                  <p v-if="!group.tasks.length" class="empty-column">拖入事项，或点击上方加号</p>
                </div>
              </section>
              <button class="add-category" @click="openCategoryModal()"><Plus :size="18" />添加分类</button>
            </div>
          </div>
        </section>

        <section v-else-if="currentView === 'week'" class="page plan-page week-page">
          <div class="period-bar"><button class="icon-button bordered" title="上一周" @click="moveWeek(-1)"><ChevronLeft :size="18" /></button><button class="period-label" @click="resetCurrentDate()">{{ weekLabel }}</button><button class="icon-button bordered" title="下一周" @click="moveWeek(1)"><ChevronRight :size="18" /></button><button class="period-today-button" @click="resetCurrentDate()"><CalendarDays :size="15" />回到本周</button></div>
          <div class="week-grid">
            <section v-for="day in weekDays" :key="day.date" :class="['week-day', { today: day.date === todayDate }]" @dragover.prevent @drop="dropOnDate(day.date)">
              <header><span class="week-day-number">{{ day.day }}</span><strong>{{ day.weekday }}</strong><button class="icon-button ghost" title="新建当天事项" @click="openTaskModal(undefined, undefined, day.date)"><Plus :size="17" /></button></header>
              <div class="day-task-list">
                <button v-for="item in tasksForDate(day.date)" :key="item.id" :class="['schedule-card', `status-${taskDisplayState(item)}`]" :style="{ '--task-color': item.categoryColor || '#8b98a8' }" :title="scheduleTaskDescription(item)" :aria-label="scheduleTaskDescription(item)" draggable="true" @dragstart="draggedTaskId = item.id" @click="openTaskModal(undefined, item)">
                  <span class="schedule-task-mark" aria-hidden="true"><Check v-if="item.status === 'done'" :size="12" /><X v-else-if="item.status === 'failed'" :size="12" /><template v-else>{{ taskPriorityOptions.get(item.priority)?.mark || '—' }}</template></span>
                  <span class="schedule-task-title">{{ item.title }}</span><time v-if="item.plannedTime">{{ item.plannedTime }}</time>
                  <span v-if="taskDisplayState(item) === 'doing'" class="task-progress" aria-hidden="true"><span :style="{ width: `${taskProgressPercent(item)}%` }"></span></span>
                </button>
              </div>
            </section>
          </div>
        </section>

        <section v-else-if="currentView === 'month'" class="page plan-page month-page">
          <div class="period-bar"><button class="icon-button bordered" title="上一个月" @click="moveMonth(-1)"><ChevronLeft :size="18" /></button><button class="period-label" @click="resetCurrentDate()">{{ monthLabel }}</button><button class="icon-button bordered" title="下一个月" @click="moveMonth(1)"><ChevronRight :size="18" /></button><button class="period-today-button" @click="resetCurrentDate()"><CalendarRange :size="15" />回到本月</button></div>
          <p v-if="anniversaryCalendarError" class="form-error">纪念日读取失败：{{ anniversaryCalendarError }} <button class="quiet-button" @click="refreshCalendarAnniversaries()">重试</button></p>
          <div class="month-calendar" :style="{ '--month-rows': monthWeekCount }">
            <div class="month-weekdays"><span v-for="label in weekdayLabels" :key="label">{{ label }}</span></div>
            <div class="month-grid">
              <section v-for="day in monthDays" :key="day.date" :class="['month-day', { muted: !day.inMonth, today: day.date === todayDate }]" @dragover.prevent @drop="dropOnDate(day.date)">
                <header>
                  <div class="month-date-meta"><time :datetime="day.date">{{ day.day }}</time><span class="month-lunar">{{ day.lunarLabel }}</span></div>
                  <span v-if="day.marker" class="month-calendar-marker" :title="day.marker">{{ day.marker }}</span>
                  <div class="month-date-actions"><button v-if="day.count > 4" class="more-items" type="button" :aria-label="`${day.date} 还有 ${day.count - 4} 项，查看当天全部事项`" aria-haspopup="dialog" :aria-expanded="monthOverflowDate === day.date" @mouseenter="openMonthOverflow(day.date, $event)" @mouseleave="scheduleMonthOverflowClose" @focus="openMonthOverflow(day.date, $event)" @blur="scheduleMonthOverflowClose" @click="openMonthOverflow(day.date, $event)">{{ day.count - 4 }}+</button><button class="icon-button ghost" title="新建当天事项" @click="openTaskModal(undefined, undefined, day.date)"><Plus :size="15" /></button><span v-if="day.holiday" class="month-holiday-badge" :class="day.holiday.isOffDay ? 'off' : 'work'" role="img" :title="holidayDescription(day.holiday)" :aria-label="holidayDescription(day.holiday)">{{ day.holiday.isOffDay ? '休' : '班' }}</span></div>
                </header>
                <div class="month-items">
                  <button v-for="item in day.anniversaries.slice(0, 4)" :key="`anniversary-${item.anniversaryId}`" :class="['month-item', 'calendar-anniversary', `kind-${item.kind}`, { commemorated: item.record?.confirmedAt }]" :title="`${item.label}，${item.record?.confirmedAt ? '已纪念' : '查看本次纪念'}`" @click="openCalendarAnniversary(item)"><span>{{ anniversaryMarks.get(item.kind) }}</span><span class="schedule-task-title">{{ item.label }}</span><Check v-if="item.record?.confirmedAt" :size="12" /></button>
                  <button v-for="item in day.tasks.slice(0, Math.max(0, 4 - day.anniversaries.length))" :key="item.id" :class="['month-item', `status-${taskDisplayState(item)}`]" :style="{ '--task-color': item.categoryColor || '#8b98a8' }" :title="scheduleTaskDescription(item)" :aria-label="scheduleTaskDescription(item)" draggable="true" @dragstart="draggedTaskId = item.id" @click="openTaskModal(undefined, item)">
                    <span class="schedule-task-mark" aria-hidden="true"><Check v-if="item.status === 'done'" :size="12" /><X v-else-if="item.status === 'failed'" :size="12" /><template v-else>{{ taskPriorityOptions.get(item.priority)?.mark || '—' }}</template></span>
                    <span class="schedule-task-title">{{ item.title }}</span><time v-if="item.plannedTime">{{ item.plannedTime }}</time>
                    <span v-if="taskDisplayState(item) === 'doing'" class="task-progress" aria-hidden="true"><span :style="{ width: `${taskProgressPercent(item)}%` }"></span></span>
                  </button>
                </div>
              </section>
            </div>
          </div>
        </section>

        <SyncSettings v-else-if="currentView === 'sync'" :key="session.id" :status="syncStatus" @state="acceptSyncState" />
        <AnniversaryPage v-else-if="currentView === 'anniversaries'" :key="session.id" :initial-id="anniversaryDetailId" :refresh-revision="syncDataRevision" />
        <section v-else-if="currentView === 'categories'" class="page settings-page">
          <section class="settings-block"><div class="settings-heading"><div><p class="eyebrow">生活分类</p><h2>分类管理</h2><span>用颜色和图标区分不同生活主题，删除分类不会删除关联事项。</span></div><button class="primary-button" @click="openCategoryModal()"><Plus :size="18" />新增分类</button></div><div v-if="categories.length" class="category-table"><div v-for="category in categories" :key="category.id" class="category-row"><span class="category-icon" :style="{ color: category.color, backgroundColor: `${category.color}22` }"><component :is="categoryIconComponent(category.icon)" :size="17" /></span><strong>{{ category.name }}</strong><small>{{ categoryTaskCount(category.id) }} 项事项</small><div><button class="icon-button ghost" title="编辑分类" @click="openCategoryModal(category)"><Pencil :size="16" /></button><button class="icon-button ghost danger" title="删除分类" @click="deleteCategory(category)"><Trash2 :size="16" /></button></div></div></div><p v-else class="empty-state">还没有分类。先为工作、生活或兴趣添加一个分类。</p></section>
        </section>

        <section v-else class="page settings-page">
          <section class="settings-block update-block"><div class="settings-heading"><div><p class="eyebrow">桌面客户端</p><h2>关于岁岁时光</h2><span>岁岁时光是一个本地优先的个人待办与时间规划应用。安装包发布后，可在此检查新版本。</span></div><button class="primary-button" :disabled="checkingUpdate" @click="handleUpdate"><RefreshCw :class="{ spinning: checkingUpdate }" :size="18" />{{ updateButtonLabel }}</button></div><div class="version-detail"><span>当前版本</span><strong>v{{ version }}</strong><span>{{ updateStatus }}</span></div></section>
          <section class="settings-block"><div class="settings-heading"><div><p class="eyebrow">本地数据</p><h2>加密备份</h2><span>导出的备份包含本机账号、分类、事项、纪念日、照片和纪念记录。恢复前会自动保存一份加密回滚备份，恢复完成后应用将重新载入。</span></div><div class="data-actions"><button class="quiet-button" @click="openBackupModal('export')"><Download :size="17" />导出备份</button><button class="primary-button" @click="openBackupModal('restore')"><Upload :size="17" />恢复备份</button></div></div></section>
        </section>
      </section>
      <button v-if="currentView !== 'anniversaries'" class="floating-add" type="button" title="新建事项" aria-label="新建事项" @click="openTaskModal()"><Plus :size="28" /></button>
    </template>

    <Teleport to="body">
      <Transition name="month-overflow">
        <section v-if="monthOverflowDate && monthOverflowTasks.length + monthOverflowAnniversaries.length > 4" ref="monthOverflowPanel" class="month-overflow-popover" :style="monthOverflowStyle" role="dialog" :aria-label="`${monthOverflowDate} 全部事项`" @mouseenter="keepMonthOverflowOpen" @mouseleave="scheduleMonthOverflowClose" @focusin="keepMonthOverflowOpen" @focusout="scheduleMonthOverflowClose">
          <p v-if="monthOverflowAnniversaries.length" class="calendar-group-label">纪念日</p>
          <button v-for="item in monthOverflowAnniversaries" :key="item.anniversaryId" :class="['month-overflow-item', 'calendar-anniversary', `kind-${item.kind}`, { commemorated: item.record?.confirmedAt }]" :title="item.label" @click="openCalendarAnniversary(item)"><span>{{ anniversaryMarks.get(item.kind) }}</span><span class="schedule-task-title">{{ item.label }}</span><Check v-if="item.record?.confirmedAt" :size="12" /></button>
          <p v-if="monthOverflowAnniversaries.length && monthOverflowTasks.length" class="calendar-group-label">待办</p>
          <button v-for="item in monthOverflowTasks" :key="item.id" type="button" :class="['month-overflow-item', `status-${taskDisplayState(item)}`]" :style="{ '--task-color': item.categoryColor || '#8b98a8' }" :title="scheduleTaskDescription(item)" :aria-label="scheduleTaskDescription(item)" @click="openTaskFromMonthOverflow(item)">
            <span class="schedule-task-mark" aria-hidden="true"><Check v-if="item.status === 'done'" :size="12" /><X v-else-if="item.status === 'failed'" :size="12" /><template v-else>{{ taskPriorityOptions.get(item.priority)?.mark || '—' }}</template></span>
            <span class="schedule-task-title">{{ item.title }}</span><time v-if="item.plannedTime">{{ item.plannedTime }}</time>
            <span v-if="taskDisplayState(item) === 'doing'" class="task-progress" aria-hidden="true"><span :style="{ width: `${taskProgressPercent(item)}%` }"></span></span>
          </button>
        </section>
      </Transition>
    </Teleport>

    <AnniversaryRecordModal v-if="activeAnniversary && session" :key="`${session.id}:${activeAnniversary.anniversaryId}:${activeAnniversary.date}`" :occurrence="activeAnniversary" @close="activeAnniversary = null" @saved="saveCalendarAnniversary" @details="showAnniversaryDetails" />

    <Transition name="modal" :duration="{ enter: 260, leave: 180 }">
      <div v-if="taskModalOpen" class="modal-backdrop task-backdrop" @mousedown.self="closeTaskModal">
      <form class="modal-panel task-modal" @mousedown="closeTaskMenusOnOutsideClick($event); handleTaskModalBlankClick($event)" @submit.prevent="persistTaskDraft()">
        <header class="task-modal-head"><span v-if="editingRepeatRule" class="task-check modal-check task-repeat" title="重复事项请在周或月视图中更新单次状态"><CircleDot :size="18" /></span><button v-else type="button" :class="['task-check', 'modal-check', taskDraftDisplayState]" :disabled="savingTask || updatingTaskStatus" :title="taskStatusActionLabel" :aria-label="taskStatusActionLabel" :aria-pressed="taskDraftStatus !== 'todo'" @click="toggleTaskStatusFromModal"><ProgressWaterCircle v-if="taskDraftDisplayState === 'doing'" :percent="displayedProgress" :size="27" color="var(--ui-primary, #3185ed)" :animated="true" /><Check v-else-if="taskDraftStatus === 'done'" :size="14" /><X v-else-if="taskDraftStatus === 'failed'" :size="14" /></button><input v-model.trim="taskDraft.title" maxlength="120" autofocus placeholder="输入事项名称" @blur="flushTaskDraftSave" /><div class="task-head-actions"><button :class="['priority-trigger', `priority-${taskDraft.priority}`]" type="button" :title="`优先级：${selectedPriorityOption.label}`" :aria-label="`设置优先级，当前${selectedPriorityOption.label}`" :aria-expanded="priorityOpen" @click="priorityOpen = !priorityOpen"><span class="priority-trigger-mark" aria-hidden="true">{{ selectedPriorityOption.mark }}</span></button><button v-if="selectedTaskCategory" class="task-category-trigger" type="button" :style="{ color: selectedTaskCategory.color, backgroundColor: `${selectedTaskCategory.color}22` }" :title="`分类：${selectedTaskCategory.name}`" :aria-label="`选择分类，当前${selectedTaskCategory.name}`" :aria-expanded="categoryMenuOpen" @click="categoryMenuOpen = !categoryMenuOpen"><component :is="categoryIconComponent(selectedTaskCategory.icon)" :size="19" /></button></div></header>
        <Transition name="popover"><div v-if="priorityOpen" class="priority-menu"><button v-for="option in priorityOptions" :key="option.value" :class="[option.value, { selected: taskDraft.priority === option.value }]" type="button" @click="selectTaskPriority(option.value)"><span class="priority-option-mark">{{ option.mark }}</span><strong>{{ option.label }}</strong><Check v-if="taskDraft.priority === option.value" :size="16" /></button></div></Transition>
        <Transition name="popover"><div v-if="categoryMenuOpen" class="task-category-menu" role="menu" aria-label="选择分类"><button v-for="category in orderedCategories" :key="category.id" type="button" :class="{ selected: taskDraft.categoryId === category.id }" role="menuitemradio" :aria-checked="taskDraft.categoryId === category.id" @click="selectTaskCategory(category.id)"><span :style="{ color: category.color, backgroundColor: `${category.color}22` }"><component :is="categoryIconComponent(category.icon)" :size="18" /></span><strong>{{ category.name }}</strong><Check v-if="taskDraft.categoryId === category.id" :size="15" /></button></div></Transition>
        <div ref="taskModalBody" class="task-modal-body" @dragover="scrollChildDrag($event)" @dragleave="leaveChildDragBody($event)">
          <section class="task-meta-list" aria-label="事项属性"><button type="button" class="task-meta-row" @click="timeOpen = true"><AlarmClock :size="20" /><span><small>日期与时间</small><strong>{{ timeSummary }}</strong></span><ChevronRight :size="18" /></button><button type="button" class="task-meta-row" :disabled="!canSetReminder" @click="openReminderSheet"><BellRing :size="20" /><span><small>提醒</small><strong>{{ reminderSummary }}</strong></span><ChevronRight :size="18" /></button><button type="button" class="task-meta-row" @click="repeatOpen = true"><CircleDot :size="20" /><span><small>重复</small><strong>{{ repeatSummary }}</strong></span><ChevronRight :size="18" /></button></section>
          <section class="subtask-section" :style="{ '--subtask-color': selectedTaskCategory?.color || '#2F80ED' }"><div class="section-label">子事项</div><p v-if="editingRepeatRule" class="subtask-hint">子事项完成状态按每次出现记录，请在周或月视图中勾选。</p><p v-else-if="editingOccurrence" class="subtask-hint">子事项名称和增删属于整个重复系列，勾选只影响本次出现。</p><div class="subtask-list"><div v-for="subtask in childDrafts" :key="subtask.id" :class="['subtask-row', { 'is-dragging': draggedChildId === subtask.id, 'is-drag-over': dragOverChildId === subtask.id && !childDropAfter, 'is-drag-over-after': dragOverChildId === subtask.id && childDropAfter }]" :data-child-id="subtask.id" draggable="true" @dragstart="startChildDrag(subtask.id, $event)" @dragover.prevent="dragOverChild(subtask.id, $event)" @drop.prevent="dropChild(subtask.id)" @dragend="endChildDrag"><button type="button" class="subtask-drag-handle" title="拖动调整顺序" aria-label="拖动调整顺序" draggable="false" @pointerdown.stop.prevent="startChildPointerDrag(subtask.id, $event)" @mousedown.stop><GripVertical :size="17" /></button><button v-if="!editingRepeatRule" type="button" :class="['task-check', { done: subtask.status === 'done' }]" :disabled="savingTask || updatingTaskStatus" :aria-label="subtask.status === 'done' ? '标记子事项为待完成' : '标记子事项为已完成'" :aria-pressed="subtask.status === 'done'" @click="toggleChildDraftStatus(subtask)"><Check v-if="subtask.status === 'done'" :size="13" /></button><input :data-subtask-id="subtask.id" v-model.trim="subtask.title" maxlength="120" placeholder="子事项" @input="syncTaskDraftStatusWithChildren" @blur="flushTaskDraftSave" @keydown.enter.prevent="addChildDraft(subtask.id)" /><button type="button" class="subtask-remove" title="删除子事项" @click="removeChildDraft(subtask.id)"><CircleMinus :size="17" /></button></div></div><button type="button" class="add-subtask" @click="addChildDraft()"><Plus :size="20" />添加子事项</button></section>
          <section v-if="taskDraft.id && !taskDraft.parentTaskId && !editingRepeatRule" class="progress-section" :style="{ '--progress-color': selectedTaskCategory?.color || '#2F80ED' }"><div class="progress-layout"><ProgressWaterCircle :percent="displayedProgress" :size="64" :color="progressWaterColor" :show-label="true" :animated="taskDraftDisplayState === 'doing'" :aria-label="`进度 ${displayedProgress}%，${progressStateLabel}`" /><div class="progress-controls"><div class="progress-head"><span class="section-label">进度</span><span :class="['progress-state', taskDraftDisplayState]">{{ progressStateLabel }}</span><label class="progress-number"><input type="number" min="0" max="100" step="1" :value="displayedProgress" :disabled="progressInputLocked" aria-label="进度百分比" @focus="selectProgressInput" @change="commitProgressInput" />%</label></div><input class="progress-range" type="range" min="0" max="100" step="1" :value="displayedProgress" :style="{ '--range-progress': `${displayedProgress}%` }" :disabled="progressInputLocked" :aria-valuetext="`${displayedProgress}%，${progressStateLabel}`" @input="previewProgress" @change="commitProgressInput" /><p class="progress-hint">{{ progressHint }}</p></div></div></section>
          <label class="notes-editor"><span class="section-label">备注</span><textarea ref="notesTextarea" v-model.trim="taskDraft.notes" rows="4" maxlength="1000" placeholder="补充一点上下文，给未来的自己。" @input="resizeNotesEditor({ keepCaretVisible: true })" @blur="flushTaskDraftSave"></textarea></label>
        </div>
        <footer><div class="task-footer-start"><button v-if="taskDraft.id" class="quiet-button danger-text" type="button" @click="deleteTaskFromModal">删除</button><button v-if="taskDraft.id && !editingRepeatRule && taskDraftStatus !== 'failed'" class="quiet-button failure-action" type="button" :disabled="savingTask || updatingTaskStatus" @click="markTaskFailed"><strong>{{ updatingTaskStatus ? '正在标记' : '失败' }}</strong></button></div><span v-if="taskSaveError || savingTask" class="task-save-state" :class="{ error: taskSaveError }">{{ taskSaveError || '正在保存…' }}</span><button v-if="taskSaveError" class="quiet-button" type="button" @click="retryTaskAutoSave">重试</button></footer>
      </form>
      </div>
    </Transition>

    <Transition name="modal" :duration="{ enter: 260, leave: 180 }">
      <div v-if="completeChildrenConfirmOpen" class="modal-backdrop nested-backdrop completion-confirm-backdrop" @mousedown.self="cancelTaskCompletion">
        <section class="modal-panel completion-confirm" role="alertdialog" aria-modal="true" aria-labelledby="completion-confirm-title" aria-describedby="completion-confirm-description">
          <div class="completion-confirm-heading"><span class="completion-confirm-icon"><Check :size="20" /></span><div><h2 id="completion-confirm-title">{{ editingOccurrence ? '完成本次全部子事项？' : '完成全部子事项？' }}</h2><p id="completion-confirm-description">{{ editingOccurrence ? `本次出现包含 ${childCountForCompletion} 个子事项。确认后将与本次事项一起全部完成。` : `该事项包含 ${childCountForCompletion} 个子事项。确认后将与父事项一起全部完成。` }}</p></div></div>
          <footer><span></span><button class="quiet-button" type="button" :disabled="updatingTaskStatus" @click="cancelTaskCompletion">取消</button><button class="primary-button" type="button" :disabled="updatingTaskStatus" autofocus @click="confirmTaskCompletion">{{ updatingTaskStatus ? '正在完成' : '全部完成' }}</button></footer>
        </section>
      </div>
    </Transition>

    <Transition name="modal" :duration="{ enter: 260, leave: 180 }">
      <div v-if="timeOpen" class="modal-backdrop nested-backdrop" @mousedown.self="timeOpen = false"><TaskDateTimePicker :selection="{ plannedDate: taskDraft.plannedDate, plannedTime: taskDraft.plannedTime, plannedEndTime: taskDraft.plannedEndTime, scheduleKind: taskDraft.scheduleKind }" @close="timeOpen = false" @save="applyTimeSelection" /></div>
    </Transition>

    <Transition name="modal" :duration="{ enter: 260, leave: 180 }">
      <div v-if="reminderOpen" class="modal-backdrop nested-backdrop" @mousedown.self="reminderOpen = false"><section class="reminder-sheet" role="dialog" aria-modal="true" aria-label="设置提醒"><header><div><small>事项提醒</small><h2>提醒时间</h2></div><button class="icon-button ghost" type="button" title="关闭" @click="reminderOpen = false"><X :size="19" /></button></header><div class="reminder-switch-row"><div><strong>是否提醒</strong><small>通过系统通知提醒你</small></div><button :class="['reminder-switch', { active: reminderEnabled }]" type="button" aria-label="开启或关闭提醒" :aria-pressed="reminderEnabled" @click="toggleReminderEnabled"><span></span></button></div><template v-if="reminderEnabled"><p class="reminder-hint">最多设置 3 个提醒</p><div class="reminder-options"><button v-for="option in reminderOptions" :key="option.value" :class="{ selected: reminderDraftOffsets.includes(option.value) }" type="button" @click="toggleReminderOffset(option.value)">{{ option.label }}</button></div></template><p class="reminder-permission">{{ reminderPermissionMessage }}<button v-if="reminderPermission === 'granted'" type="button" :disabled="sendingReminderTest" @click="sendReminderTest">{{ sendingReminderTest ? '正在发送' : '发送测试通知' }}</button><button v-if="reminderPermission === 'not_determined'" type="button" :disabled="requestingReminderPermission" @click="requestReminderAccess">{{ requestingReminderPermission ? '正在请求' : '允许系统通知' }}</button><button v-if="reminderPermission === 'denied' || reminderPermission === 'granted'" type="button" @click="openReminderSettings">打开系统设置</button><button v-else-if="reminderPermission === 'error'" type="button" :disabled="requestingReminderPermission" @click="requestReminderAccess">{{ requestingReminderPermission ? '正在重试' : '重新尝试' }}</button></p><footer><span></span><button class="quiet-button" type="button" @click="reminderOpen = false">取消</button><button class="primary-button" type="button" @click="saveReminderSettings">保存</button></footer></section></div>
    </Transition>

    <Transition name="modal" :duration="{ enter: 260, leave: 180 }">
      <div v-if="reminderPermissionGuideOpen" class="modal-backdrop nested-backdrop reminder-permission-backdrop" @mousedown.self="reminderPermissionGuideOpen = false"><section class="modal-panel reminder-permission-dialog" role="alertdialog" aria-modal="true" aria-labelledby="reminder-permission-title" aria-describedby="reminder-permission-description"><span class="reminder-permission-icon"><BellRing :size="22" /></span><div><h2 id="reminder-permission-title">{{ reminderPermissionGuideTitle }}</h2><p id="reminder-permission-description">{{ reminderPermissionGuideDescription }}</p></div><footer><span></span><button class="quiet-button" type="button" :disabled="requestingReminderPermission" @click="reminderPermissionGuideOpen = false">暂不启用</button><button v-if="reminderPermission === 'denied'" class="primary-button" type="button" @click="openReminderSettings">打开系统设置</button><button v-else class="primary-button" type="button" :disabled="requestingReminderPermission" @click="requestReminderAccess">{{ requestingReminderPermission ? '正在请求' : reminderPermission === 'error' ? '重新尝试' : '允许通知' }}</button></footer></section></div>
    </Transition>

    <Transition name="modal" :duration="{ enter: 260, leave: 180 }">
      <div v-if="repeatOpen" class="modal-backdrop nested-backdrop" @mousedown.self="repeatOpen = false"><section class="repeat-sheet"><header><button class="quiet-button" @click="repeatOpen = false">取消</button><h2>选择重复</h2><span></span></header><div class="repeat-list"><button v-for="option in repeatOptions" :key="option.value" :class="{ selected: repeatDraft.kind === option.value }" @click="chooseRepeat(option.value)"><div><strong>{{ option.label }}</strong><small>{{ option.hint }}</small></div><Check v-if="repeatDraft.kind === option.value" :size="18" /></button></div><div v-if="repeatDraft.kind !== 'none'" class="repeat-config"><label v-if="needsInterval">每隔<input v-model.number="repeatDraft.interval" min="1" max="365" type="number" />天</label><label>结束<select v-model="repeatDraft.endMode"><option value="never">永不结束</option><option value="date">指定日期</option><option value="count">固定次数</option></select></label><label v-if="repeatDraft.endMode === 'date'">结束日期<DatePickerField v-model="repeatDraft.endDate" block clearable aria-label="重复结束日期" /></label><label v-if="repeatDraft.endMode === 'count'">次数<input v-model.number="repeatDraft.count" min="1" max="999" type="number" /></label></div><footer><span></span><button class="primary-button" @click="applyRepeat">保存规则</button></footer></section></div>
    </Transition>

    <Transition name="modal">
      <div v-if="categoryModalOpen" class="modal-backdrop" @mousedown.self="categoryModalOpen = false"><form class="modal-panel category-modal" @submit.prevent="saveCategoryForm"><header><div><h2>{{ categoryDraft.id ? '编辑分类' : '新建分类' }}</h2></div><button class="icon-button ghost" type="button" title="关闭" @click="categoryModalOpen = false"><X :size="20" /></button></header><label class="field wide"><span>分类名称</span><input v-model.trim="categoryDraft.name" maxlength="20" autofocus placeholder="例如：阅读" /></label><div class="icon-picker"><span>分类图标</span><div><button v-for="option in categoryIconOptions" :key="option.value" :class="['icon-choice', { selected: categoryDraft.icon === option.value }]" type="button" :title="option.label" :aria-label="option.label" @click="categoryDraft.icon = option.value"><component :is="option.icon" :size="18" /></button></div></div><div class="color-picker"><span>分类颜色</span><button v-for="color in colors" :key="color" :class="['color-choice', { selected: categoryDraft.color === color }]" type="button" :style="{ backgroundColor: color }" @click="categoryDraft.color = color"><Check :size="15" /></button></div><footer><span></span><button class="quiet-button" type="button" @click="categoryModalOpen = false">取消</button><button class="primary-button" :disabled="savingCategory">{{ savingCategory ? '正在保存' : '保存分类' }}</button></footer></form></div>
    </Transition>

    <Transition name="modal">
      <div v-if="backupModalOpen" class="modal-backdrop" @mousedown.self="closeBackupModal"><form class="modal-panel backup-modal" @submit.prevent="submitBackup"><header><div><p class="eyebrow">{{ backupMode === 'export' ? '导出加密备份' : '恢复加密备份' }}</p><h2>{{ backupMode === 'export' ? '留一份安心的副本' : '从备份恢复数据' }}</h2></div><button class="icon-button ghost" type="button" title="关闭" @click="closeBackupModal"><X :size="20" /></button></header><p class="backup-tip">{{ backupMode === 'export' ? '请设置至少 8 位的备份密码。密码无法找回。' : '请选择此前导出的备份文件，并输入它的备份密码。' }}</p><label class="field wide"><span>备份密码</span><input v-model="backupPassword" type="password" minlength="8" autocomplete="new-password" autofocus placeholder="至少 8 位" /></label><label v-if="backupMode === 'export'" class="field wide"><span>确认备份密码</span><input v-model="backupPasswordConfirmation" type="password" minlength="8" autocomplete="new-password" placeholder="再次输入备份密码" /></label><p v-if="backupError" class="form-error">{{ backupError }}</p><footer><span></span><button class="quiet-button" type="button" :disabled="backupInProgress" @click="closeBackupModal">取消</button><button class="primary-button" :disabled="backupInProgress">{{ backupInProgress ? '正在处理' : backupMode === 'export' ? '选择位置并导出' : '选择备份并恢复' }}</button></footer></form></div>
    </Transition>

    <Transition name="notice"><div v-if="notice" class="notice" :class="notice.type">{{ notice.text }}</div></Transition>
  </main>
</template>

<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, onMounted, reactive, ref, watch } from 'vue'
import AnniversaryPage from './components/AnniversaryPage.vue'
import AnniversaryRecordModal from './components/AnniversaryRecordModal.vue'
import SyncSettings from './components/SyncSettings.vue'
import { getSyncStatus, nowSync, onSyncState, type SyncStatus } from './api/native'
import { anniversaryOccurrences, anniversaryTypes } from '../../shared/anniversary.mjs'
import { listAnniversaries, listAnniversaryRecords } from './api/native'
import type { AnniversarySummary, AnniversaryRecord, AnniversaryOccurrence } from './types'
import { AlarmClock, ArrowRight, BellRing, BookOpen, BriefcaseBusiness, CalendarDays, CalendarHeart, CalendarRange, Check, ChevronLeft, ChevronRight, CircleDot, CircleMinus, Dumbbell, Download, Eye, EyeOff, GripVertical, HeartPulse, House, Info, Lightbulb, LayoutGrid, LogOut, Pencil, Plane, Plus, RefreshCw, RotateCcw, Search, ShoppingBag, Tags as CategoryIcon, Target, Trash2, Upload, UsersRound, Utensils, WalletCards, X } from 'lucide-vue-next'
import { completeTaskWithChildren, createAccount, currentVersion, exportEncryptedBackup, formatUpdateError, getBootState, getCachedHolidayCalendar, getLastTaskCategory, getLastTaskPriority, listCategories, listTaskChildren, listTasks, loginUser, logoutUser, refreshHolidayCalendar, removeCategory, removeTask, rescheduleTask, restoreEncryptedBackup, saveCategory, saveLastTaskCategory, saveLastTaskPriority, saveShowCompleted, saveTask, setTaskProgress, setTaskStatus, syncTaskChildren } from './api/native'
import type { UpdateCheckResult } from './api/native'
import AppNotificationCenter from './components/AppNotificationCenter.vue'
import TaskDateTimePicker, { type TaskTimeSelection } from './components/TaskDateTimePicker.vue'
import DatePickerField from './components/DatePickerField.vue'
import ProgressWaterCircle from './components/ProgressWaterCircle.vue'
import { createTaskReminderScheduler, getReminderPermission, openReminderNotificationSettings, requestReminderPermission, sendReminderTestNotification, type ReminderPermission, type ReminderPermissionResult } from './composables/use-task-reminders'
import type { BootState, Category, HolidayDay, Priority, RepeatRule, ScheduleKind, ShowCompletedByView, Task, TaskInput, TaskView, UserSession } from './types'
import { resolveCalendarMeta } from './utils/calendar-meta'
import { isRepeatingTask, parseOccurrenceId, parseOverrides, parseRepeatRule, tasksForDate as resolveTasksForDate } from './utils/task-occurrence'

type View = TaskView | 'categories' | 'anniversaries' | 'about' | 'sync'
type Notice = { text: string; type: 'success' | 'error' }
type TaskDisplayState = Task['status'] | 'doing'

const colors = ['#4D82D5', '#13A66A', '#E96E4D', '#C65376', '#DE9A22', '#7457D9', '#3489C5', '#D95B8D', '#2DAD96', '#D66A3A', '#70964A', '#8A6B54', '#557DCC', '#D3505A', '#599F82', '#7A7FBE']
const weekdayLabels = ['周一', '周二', '周三', '周四', '周五', '周六', '周日']
const booting = ref(true)
const bootState = ref<BootState | null>(null)
const session = ref<UserSession | null>(null)
const currentView = ref<View>('all')
const sidebarCollapsed = ref(false)
const sidebarDesktop = ref(window.innerWidth > 700)
const sidebarCompact = computed(() => sidebarCollapsed.value && sidebarDesktop.value)
const sidebarTooltip = ref('')
const sidebarTooltipStyle = ref<Record<string, string>>({})
const SIDEBAR_STORAGE_KEY = 'sui-time:sidebar-collapsed'
let sidebarTooltipTimer: number | undefined
let sidebarTooltipTrigger: HTMLButtonElement | null = null
const categories = ref<Category[]>([])
const tasks = ref<Task[]>([])
const calendarAnniversaries = ref<AnniversarySummary[]>([])
const calendarAnniversaryRecords = ref<AnniversaryRecord[]>([])
const activeAnniversary = ref<AnniversaryOccurrence | null>(null)
const anniversaryDetailId = ref('')
const anniversaryCalendarError = ref('')
const anniversaryMarks = new Map(anniversaryTypes.map(type => [type.value, type.mark]))
let anniversaryRequestId = 0
const search = ref('')
const rangeStart = ref('')
const rangeEnd = ref('')
const showCompletedByView = ref<ShowCompletedByView>({ all: false, week: false, month: false })
const weekAnchor = ref(todayString())
const monthAnchor = ref(todayString())
const todayDate = ref(todayString())
const holidayByDate = ref<Record<string, HolidayDay>>({})
const draggedTaskId = ref<string | null>(null)
const monthOverflowDate = ref<string | null>(null)
const monthOverflowPanel = ref<HTMLElement | null>(null)
const monthOverflowStyle = ref<Record<string, string>>({})
const version = ref('0.6.0')
const notice = ref<Notice | null>(null)
const submitting = ref(false)
const savingShowCompleted = ref(false)
const authError = ref('')
const checkingUpdate = ref(false)
const updateStatus = ref('尚未检查更新')
const notificationCenter = ref<{ checkForUpdate: (openWhenFound?: boolean) => Promise<UpdateCheckResult | null>; closePopover: () => void } | null>(null)
const brandMenu = ref<HTMLElement | null>(null)
const brandMenuTrigger = ref<HTMLButtonElement | null>(null)
const brandMenuStyle = ref<Record<string, string>>({})
const brandMenuOpen = ref(false)
const taskModalOpen = ref(false)
const lastTaskCategoryId = ref<string | null>(null)
const lastTaskPriority = ref<Priority>('not_urgent_not_important')
const categoryModalOpen = ref(false)
const backupModalOpen = ref(false)
const backupMode = ref<'export' | 'restore'>('export')
const backupPassword = ref('')
const backupPasswordConfirmation = ref('')
const backupError = ref('')
const backupInProgress = ref(false)
const savingTask = ref(false)
const updatingTaskStatus = ref(false)
const savingCategory = ref(false)
const authForm = reactive({ username: '', password: '' })
const taskDraft = reactive<TaskInput>({ title: '', categoryId: null, plannedDate: null, plannedTime: null, plannedEndTime: null, scheduleKind: 'all_day', priority: 'not_urgent_not_important', repeatRule: '{"kind":"none"}', occurrenceOverrides: '{}', reminderOffsets: [], parentTaskId: null, failureReason: null, notes: '' })
const categoryDraft = reactive<{ id?: string; name: string; color: string; icon: string; sortOrder: number }>({ name: '', color: colors[0], icon: 'briefcase-business', sortOrder: 0 })
const priorityOpen = ref(false)
const categoryMenuOpen = ref(false)
const completeChildrenConfirmOpen = ref(false)
const childCountForCompletion = ref(0)
const timeOpen = ref(false)
const reminderOpen = ref(false)
const repeatOpen = ref(false)
const reminderPermission = ref<ReminderPermission>('unsupported')
const reminderPermissionDetail = ref('')
const reminderDraftOffsets = ref<number[]>([])
const reminderPermissionGuideOpen = ref(false)
const requestingReminderPermission = ref(false)
const sendingReminderTest = ref(false)
const childDrafts = ref<Task[]>([])
const taskModalBody = ref<HTMLElement | null>(null)
const notesTextarea = ref<HTMLTextAreaElement | null>(null)
const deletedChildIds = ref<string[]>([])
const persistedChildIds = ref<Set<string>>(new Set())
const taskDraftStatus = ref<Task['status']>('todo')
const taskProgress = ref(0)
const persistedProgress = ref(0)
const progressSaving = ref(false)
const draggedChildId = ref<string | null>(null)
const dragOverChildId = ref<string | null>(null)
const childDropAfter = ref(false)
let childDragScrollFrame: number | undefined
let childDragScrollSpeed = 0
const taskSaveError = ref('')
const taskDraftDirty = ref(false)
const taskAutoSaveQueued = ref(false)
const taskAutoSaveSuspended = ref(false)
const priorityOptions: Array<{ value: Priority; label: string; mark: string }> = [
  { value: 'urgent_important', label: '重要且紧急', mark: 'I' }, { value: 'important_not_urgent', label: '重要不紧急', mark: 'II' },
  { value: 'urgent_not_important', label: '不重要但紧急', mark: 'III' }, { value: 'not_urgent_not_important', label: '不重要不紧急', mark: 'IV' }
]
const taskPriorityOrder = new Map(priorityOptions.map((option, index) => [option.value, index]))
const taskPriorityOptions = new Map(priorityOptions.map(option => [option.value, option]))
const categoryIconOptions = [
  { value: 'tags', label: '通用分类', icon: CategoryIcon }, { value: 'briefcase-business', label: '工作', icon: BriefcaseBusiness },
  { value: 'house', label: '生活', icon: House },
  { value: 'book-open', label: '学习成长', icon: BookOpen }, { value: 'heart-pulse', label: '健康', icon: HeartPulse },
  { value: 'dumbbell', label: '运动', icon: Dumbbell }, { value: 'wallet-cards', label: '财务', icon: WalletCards },
  { value: 'users-round', label: '家庭', icon: UsersRound }, { value: 'plane', label: '出行', icon: Plane },
  { value: 'utensils', label: '餐饮', icon: Utensils }, { value: 'shopping-bag', label: '购物', icon: ShoppingBag },
  { value: 'target', label: '目标', icon: Target }, { value: 'lightbulb', label: '灵感', icon: Lightbulb }
]
function categoryIconComponent(icon: string | null) {
  return categoryIconOptions.find(option => option.value === icon)?.icon || CategoryIcon
}
const selectedPriorityOption = computed(() => priorityOptions.find(option => option.value === taskDraft.priority) || priorityOptions[0])
const effectiveChildDrafts = computed(() => childDrafts.value.filter(item => item.title.trim()))
const activeTaskView = computed<TaskView | null>(() => ['all', 'week', 'month'].includes(currentView.value) ? currentView.value as TaskView : null)
const showCompleted = computed(() => activeTaskView.value ? showCompletedByView.value[activeTaskView.value] : false)
const repeatOptions: Array<{ value: RepeatRule['kind']; label: string; hint: string }> = [
  { value: 'none', label: '不重复', hint: '' }, { value: 'daily', label: '每天', hint: '每天重复' }, { value: 'every_days', label: '任意多天', hint: '按天数间隔' }, { value: 'weekly', label: '每周', hint: '每周同一天' }, { value: 'weekly_slots', label: '每周（不同天、不同时间）', hint: '可配置多个时段' }, { value: 'workdays', label: '每周工作日', hint: '周一至周五' }, { value: 'monthly', label: '每月', hint: '每月同一天' }, { value: 'monthly_slots', label: '每月（不同天、不同时间）', hint: '可配置多个日期' }, { value: 'yearly', label: '每年', hint: '每年同一天' }, { value: 'memory', label: '记忆曲线', hint: '1、2、4、7、15 天' }, { value: 'custom', label: '自定义', hint: '按自定义周期重复' }
]
const repeatDraft = reactive<RepeatRule>({ kind: 'none', interval: 1, endMode: 'never' })
const editingOccurrence = ref<{ source: Task; date: string } | null>(null)
const editingRepeatRule = computed(() => !editingOccurrence.value && parseRepeatRule(taskDraft.repeatRule).kind !== 'none')
const childProgressTotal = computed(() => effectiveChildDrafts.value.length)
const childProgressDone = computed(() => effectiveChildDrafts.value.filter(item => item.status === 'done').length)
const displayedProgress = computed(() => {
  if (childProgressTotal.value) {
    if (childProgressDone.value >= childProgressTotal.value) return 100
    return Math.min(99, Math.round(childProgressDone.value / childProgressTotal.value * 100))
  }
  return Math.min(100, Math.max(0, Math.round(taskProgress.value)))
})
const taskDraftDisplayState = computed<TaskDisplayState>(() => {
  if (taskDraftStatus.value === 'done') return 'done'
  if (taskDraftStatus.value === 'failed') return 'failed'
  return displayedProgress.value > 0 ? 'doing' : 'todo'
})
const progressStateLabel = computed(() => taskDraftDisplayState.value === 'done' ? '已完成' : taskDraftDisplayState.value === 'failed' ? '失败' : taskDraftDisplayState.value === 'doing' ? '进行中' : '未开始')
const progressWaterColor = computed(() => taskDraftStatus.value === 'done' ? '#2f9d6a' : taskDraftStatus.value === 'failed' ? '#c05a60' : selectedTaskCategory.value?.color || '#2F80ED')
const taskStatusActionLabel = computed(() => {
  if (taskDraftStatus.value === 'failed') return '失败，点击恢复为待完成'
  if (taskDraftStatus.value === 'done') return '已完成，点击恢复为待完成'
  return taskDraftDisplayState.value === 'doing' ? `进行中 ${displayedProgress.value}%，点击标记为已完成` : '待完成，点击标记为已完成'
})
const progressInputLocked = computed(() => progressSaving.value || savingTask.value || updatingTaskStatus.value || !taskDraft.id || Boolean(taskDraft.parentTaskId) || editingRepeatRule.value || taskDraftStatus.value !== 'todo' || childProgressTotal.value > 0)
const progressHint = computed(() => {
  if (taskDraftStatus.value === 'failed') return '恢复为待完成后可调整进度'
  if (taskDraftStatus.value === 'done') return '已完成事项进度固定为 100%'
  if (childProgressTotal.value) return `由 ${childProgressDone.value}/${childProgressTotal.value} 个子事项自动计算`
  if (editingOccurrence.value) return '本次进度仅影响当前这一天'
  return '拖动滑块或输入百分比，100% 即完成'
})
const reminderOptions = [
  { value: 0, label: '准时提醒' }, { value: 5, label: '提前 5 分钟' }, { value: 15, label: '提前 15 分钟' },
  { value: 30, label: '提前 30 分钟' }, { value: 60, label: '提前 1 小时' }, { value: 120, label: '提前 2 小时' }
]

const viewMeta = computed(() => ({
  all: { title: '全部事项', subtitle: '' },
  week: { title: '我的一周', subtitle: '' },
  month: { title: '我的一月', subtitle: '' },
  categories: { title: '分类管理', subtitle: '' },
  anniversaries: { title: '纪念日', subtitle: '' },
  sync: { title: '账号与同步', subtitle: '' },
  about: { title: '关于岁岁时光', subtitle: '' }
}[currentView.value]))

const visibleTasks = computed(() => tasks.value.filter(item => !item.parentTaskId && (showCompleted.value || item.status === 'todo')))
const taskGroups = computed(() => categories.value.map(category => ({ ...category, tasks: visibleTasks.value.filter(item => item.categoryId === category.id).sort(compareTaskStatus) })))
const selectedTaskCategory = computed(() => categories.value.find(category => category.id === taskDraft.categoryId))
const orderedCategories = computed(() => [...categories.value].sort((left, right) => left.sortOrder - right.sortOrder))
const weekDays = computed(() => weekDates(weekAnchor.value).map((date, index) => ({ date, day: Number(date.slice(-2)), weekday: weekdayLabels[index] })))
const monthCalendarDays = computed(() => calendarDays(monthAnchor.value))
const visibleHolidayYears = computed(() => [...new Set(monthCalendarDays.value.map(day => Number(day.date.slice(0, 4))))])
const monthAnniversaries = computed(() => {
  const days = monthCalendarDays.value
  const map = new Map<string, AnniversaryOccurrence[]>()
  for (const item of anniversaryOccurrences(calendarAnniversaries.value, days[0].date, days[days.length - 1].date, calendarAnniversaryRecords.value)) {
    const list = map.get(item.date) || []
    list.push(item)
    map.set(item.date, list)
  }
  return map
})
const monthDays = computed(() => monthCalendarDays.value.map(day => {
  const dayTasks = tasksForDate(day.date)
  const anniversaries = monthAnniversaries.value.get(day.date) || []
  return { ...day, ...resolveCalendarMeta(day.date), holiday: holidayByDate.value[day.date] || null, tasks: dayTasks, anniversaries, count: dayTasks.length + anniversaries.length }
}))
const monthWeekCount = computed(() => monthDays.value.length / 7)
const monthOverflowTasks = computed(() => monthDays.value.find(day => day.date === monthOverflowDate.value)?.tasks || [])
const monthOverflowAnniversaries = computed(() => monthDays.value.find(day => day.date === monthOverflowDate.value)?.anniversaries || [])
const weekLabel = computed(() => formatMonth(weekAnchor.value))
const monthLabel = computed(() => formatMonth(monthAnchor.value))
const updateButtonLabel = computed(() => checkingUpdate.value ? '正在检查' : '检查更新')
const timeSummary = computed(() => taskDraft.scheduleKind === 'all_day' ? (taskDraft.plannedDate || '设置时间') : taskDraft.scheduleKind === 'range' ? `${taskDraft.plannedDate || '未设日期'} ${taskDraft.plannedTime || '--:--'}-${taskDraft.plannedEndTime || '--:--'}` : `${taskDraft.plannedDate || '未设日期'} ${taskDraft.plannedTime || '未设时间'}`)
const repeatSummary = computed(() => repeatOptions.find(option => option.value === repeatDraft.kind)?.label || '添加重复')
const needsInterval = computed(() => ['every_days', 'custom'].includes(repeatDraft.kind))
const canSetReminder = computed(() => Boolean(!taskDraft.parentTaskId && taskDraft.plannedDate && taskDraft.plannedTime && taskDraft.scheduleKind !== 'all_day'))
const reminderEnabled = computed(() => reminderDraftOffsets.value.length > 0)
const reminderSummary = computed(() => {
  if (!canSetReminder.value) return '设置时间后可添加提醒'
  if (!taskDraft.reminderOffsets.length) return '不提醒'
  const summary = taskDraft.reminderOffsets.map(formatReminderOffset).join('、')
  return ['not_determined', 'denied', 'error'].includes(reminderPermission.value) ? `${summary} · 需允许通知` : summary
})
const reminderPermissionMessage = computed(() => {
  if (reminderPermission.value === 'granted') return reminderPermissionDetail.value || '系统通知已允许。提醒仅在应用运行期间排程，横幅和声音受系统通知设置及专注模式影响。'
  if (reminderPermission.value === 'unsupported') return '仅桌面客户端支持系统提醒。'
  if (reminderPermission.value === 'not_determined') return '提醒配置可保存，需允许岁岁时光发送系统通知后才能送达。'
  if (reminderPermission.value === 'error') return reminderPermissionDetail.value || '无法确认 macOS 通知权限，请重新尝试。'
  return '提醒配置可保存，但尚不能送达。请在系统通知设置中允许“岁岁时光”发送通知。'
})
const reminderPermissionGuideTitle = computed(() => reminderPermission.value === 'denied' ? '需要开启系统通知' : reminderPermission.value === 'error' ? '无法请求系统通知' : '允许系统通知')
const reminderPermissionGuideDescription = computed(() => {
  if (reminderPermission.value === 'denied') return '提醒配置已保留。请在系统设置中允许“岁岁时光”发送通知，返回应用后自动恢复未来提醒的排程。'
  if (reminderPermission.value === 'error') return reminderPermissionDetail.value || 'macOS 未能完成通知授权，请确认应用仍在运行后重新尝试。'
  return '岁岁时光会在事项到达提醒时间时向你发送系统通知。'
})

let reminderScheduler: ReturnType<typeof createTaskReminderScheduler> | null = null
let monthOverflowTrigger: HTMLElement | null = null
let monthOverflowCloseTimer: number | undefined
let holidayRefreshRequestId = 0
const syncStatus = ref<SyncStatus | null>(null)
const syncDataRevision = ref(0)
const sidebarRefreshing = ref(false)
let stopSyncState: (() => void) | undefined
let appDisposed = false
let focusSyncPending = false
let lastFocusSyncAt = 0
let syncRefreshFlight: Promise<boolean> | null = null
let syncRefreshOwner: string | undefined
let syncRefreshQueued = false
let syncStateVersion = 0

function acceptSyncState(status: SyncStatus) {
  if (appDisposed || !session.value) return
  const previous = syncStatus.value
  syncStateVersion++
  syncStatus.value = status
  // 只响应成功完成或首次绑定；读取数据不会再请求同步。
  if (status.bound && !status.syncing && !status.error && !status.needsReauth
    && (previous?.syncing || (previous && !previous.bound) || (status.lastSyncAt !== null && status.lastSyncAt !== previous?.lastSyncAt))) {
    void refreshAfterSync()
  }
}

function refreshAfterSync(): Promise<boolean> {
  const ownerId = session.value?.id
  if (syncRefreshFlight && syncRefreshOwner === ownerId) { syncRefreshQueued = true; return syncRefreshFlight }
  syncRefreshOwner = ownerId
  const flight = (async () => {
    try {
      do {
        syncRefreshQueued = false
        if (appDisposed || !ownerId || session.value?.id !== ownerId) return false
        await Promise.all([refreshData(), refreshCalendarAnniversaries(true)])
        if (appDisposed || session.value?.id !== ownerId) return false
        syncDataRevision.value++
      } while (syncRefreshQueued)
      return true
    } catch (error) {
      if (!appDisposed && session.value?.id === ownerId) showNotice(`同步后刷新数据失败：${messageOf(error)}`, 'error')
      return false
    }
  })().finally(() => { if (syncRefreshFlight === flight) { syncRefreshFlight = null; syncRefreshOwner = undefined } })
  syncRefreshFlight = flight
  return flight
}

async function loadSyncStatus() {
  const ownerId = session.value?.id
  const version = syncStateVersion
  try {
    const status = await getSyncStatus()
    if (!appDisposed && ownerId && session.value?.id === ownerId && version === syncStateVersion) syncStatus.value = status
  } catch { /* 自动读取可静默失败，设置页提供刷新与错误提示。 */ }
}

async function syncOnFocus() {
  const status = syncStatus.value
  if (!session.value || !status?.configured || !status.bound || status.syncing || focusSyncPending || sidebarRefreshing.value || Date.now() - lastFocusSyncAt < 1500) return
  focusSyncPending = true
  lastFocusSyncAt = Date.now()
  const ownerId = session.value.id
  const version = syncStateVersion
  try {
    const result = await nowSync()
    if (!appDisposed && session.value?.id === ownerId && version === syncStateVersion) acceptSyncState(result)
  } catch { /* 聚焦同步静默失败，手动同步仍展示失败原因。 */ }
  finally { focusSyncPending = false }
}

function handleWindowFocus() {
  void syncOnFocus()
  if (reminderOpen.value || reminderPermissionGuideOpen.value) void refreshReminderPermission()
  if (session.value) void refreshVisibleHolidayCalendar(true)
  todayDate.value = todayString()
  if (session.value && currentView.value === 'month') void refreshCalendarAnniversaries()
}

function handleVisibilityChange() {
  if (document.visibilityState === 'visible') handleWindowFocus()
}

onMounted(async () => {
  try {
    sidebarCollapsed.value = localStorage.getItem(SIDEBAR_STORAGE_KEY) === 'true'
  } catch {
    sidebarCollapsed.value = false
  }
  document.addEventListener('mousedown', closeBrandMenuOnOutsideClick)
  document.addEventListener('keydown', closeSidebarOnEscape)
  document.addEventListener('scroll', closeSidebarTooltip, true)
  document.addEventListener('mousedown', closeMonthOverflowOnOutsideClick)
  document.addEventListener('keydown', closeMonthOverflowOnEscape)
  document.addEventListener('keydown', closeTaskModalOnEscape)
  document.addEventListener('scroll', closeMonthOverflowOnScroll, true)
  window.addEventListener('resize', closeMonthOverflow)
  window.addEventListener('resize', handleSidebarResize)
  window.addEventListener('resize', handleNotesEditorResize)
  window.addEventListener('blur', flushTaskDraftOnWindowBlur)
  window.addEventListener('focus', handleWindowFocus)
  document.addEventListener('visibilitychange', handleVisibilityChange)
  try {
    const unlisten = await onSyncState(acceptSyncState)
    if (appDisposed) { unlisten(); return }
    stopSyncState = unlisten
  } catch { /* 监听不可用时仍可从设置页手动读取状态。 */ }
  if (appDisposed) return
  try {
    version.value = await currentVersion()
    bootState.value = await getBootState()
    session.value = bootState.value.session
    showCompletedByView.value = session.value?.showCompletedByView ?? { all: false, week: false, month: false }
    if (session.value) {
      await refreshData()
      void refreshVisibleHolidayCalendar(true)
      await loadLastTaskCategory()
      await loadLastTaskPriority()
      scheduleMidnightRefresh()
      startReminderScheduler()
    }
  } catch (error) {
    authError.value = messageOf(error)
  } finally {
    booting.value = false
  }
})

onBeforeUnmount(() => {
  appDisposed = true
  syncStateVersion++
  stopSyncState?.()
  endChildDrag()
  dataRequestId++
  anniversaryRequestId++
  document.removeEventListener('mousedown', closeBrandMenuOnOutsideClick)
  document.removeEventListener('keydown', closeSidebarOnEscape)
  document.removeEventListener('scroll', closeSidebarTooltip, true)
  document.removeEventListener('mousedown', closeMonthOverflowOnOutsideClick)
  document.removeEventListener('keydown', closeMonthOverflowOnEscape)
  document.removeEventListener('keydown', closeTaskModalOnEscape)
  document.removeEventListener('scroll', closeMonthOverflowOnScroll, true)
  window.removeEventListener('resize', closeMonthOverflow)
  window.removeEventListener('resize', handleSidebarResize)
  window.removeEventListener('resize', handleNotesEditorResize)
  window.removeEventListener('blur', flushTaskDraftOnWindowBlur)
  window.removeEventListener('focus', handleWindowFocus)
  document.removeEventListener('visibilitychange', handleVisibilityChange)
  window.clearTimeout(filterTimer)
  window.clearTimeout(midnightRefreshTimer)
  window.clearTimeout(monthOverflowCloseTimer)
  closeSidebarTooltip()
  reminderScheduler?.stop()
})

let filterTimer: number | undefined
let midnightRefreshTimer: number | undefined
let dataRequestId = 0
watch([search, rangeStart, rangeEnd], () => {
  if (!session.value) return
  window.clearTimeout(filterTimer)
  filterTimer = window.setTimeout(() => { void refreshData() }, 180)
})
watch(monthAnchor, () => {
  if (session.value) void refreshVisibleHolidayCalendar(false)
  if (session.value && currentView.value === 'month') void refreshCalendarAnniversaries()
})
watch(() => session.value?.id, () => { anniversaryRequestId++; calendarAnniversaries.value = []; calendarAnniversaryRecords.value = []; activeAnniversary.value = null; anniversaryDetailId.value = ''; anniversaryCalendarError.value = ''; if (session.value && currentView.value === 'month') void refreshCalendarAnniversaries() }, { flush: 'sync' })
watch(() => session.value?.id, () => {
  syncStateVersion++
  syncStatus.value = null
  lastFocusSyncAt = 0
  if (session.value) void loadSyncStatus()
}, { flush: 'sync' })
watch(currentView, view => { activeAnniversary.value = null; if (view === 'month' && session.value) void refreshCalendarAnniversaries() })
watch([currentView, monthAnchor, showCompleted], closeMonthOverflow)
watch(currentView, view => {
  closeSidebarTooltip()
  if (!session.value || !['all', 'week', 'month'].includes(view)) return
  void refreshData().catch(error => showNotice(messageOf(error), 'error'))
})
watch([taskDraft, repeatDraft, childDrafts], () => {
  if (taskModalOpen.value && !taskAutoSaveSuspended.value) taskDraftDirty.value = true
}, { deep: true, flush: 'sync' })

async function submitAuth() {
  if (!authForm.username || !authForm.password || submitting.value) return
  submitting.value = true
  authError.value = ''
  try {
    const input = { ...authForm }
    session.value = bootState.value?.needsSetup ? await createAccount(input) : await loginUser(input)
    showCompletedByView.value = session.value.showCompletedByView
    if (bootState.value) bootState.value.needsSetup = false
    await refreshData()
    void refreshVisibleHolidayCalendar(true)
    await loadLastTaskCategory()
    await loadLastTaskPriority()
    scheduleMidnightRefresh()
    startReminderScheduler()
  } catch (error) {
    authError.value = messageOf(error)
  } finally {
    submitting.value = false
  }
}

async function refreshData() {
  const requestId = ++dataRequestId
  const ownerId = session.value?.id
  const query = { search: search.value || undefined, startDate: rangeStart.value || undefined, endDate: rangeEnd.value || undefined, includeCompleted: showCompleted.value }
  const [nextCategories, nextTasks] = await Promise.all([listCategories(), listTasks(query)])
  if (requestId !== dataRequestId || session.value?.id !== ownerId) return
  categories.value = nextCategories
  tasks.value = nextTasks
  if (lastTaskCategoryId.value && !nextCategories.some(category => category.id === lastTaskCategoryId.value)) lastTaskCategoryId.value = nextCategories[0]?.id ?? null
}

async function refreshCalendarAnniversaries(strict = false) {
  if (!session.value) return
  const ownerId = session.value.id
  const requestId = ++anniversaryRequestId
  const days = monthCalendarDays.value
  try {
    const [items, records] = await Promise.all([listAnniversaries(), listAnniversaryRecords({ startDate: days[0].date, endDate: days[days.length - 1].date })])
    if (requestId !== anniversaryRequestId || session.value?.id !== ownerId) return
    calendarAnniversaries.value = items
    calendarAnniversaryRecords.value = records
    anniversaryCalendarError.value = ''
  } catch (cause) {
    if (requestId === anniversaryRequestId && session.value?.id === ownerId) {
      anniversaryCalendarError.value = messageOf(cause)
      if (strict) throw cause
    }
  }
}
function openCalendarAnniversary(item: AnniversaryOccurrence) { closeMonthOverflow(); activeAnniversary.value = item }
function saveCalendarAnniversary(record: AnniversaryRecord) {
  calendarAnniversaryRecords.value = [...calendarAnniversaryRecords.value.filter(item => item.anniversaryId !== record.anniversaryId || item.date !== record.date), record]
}
function showAnniversaryDetails(id: string) { activeAnniversary.value = null; anniversaryDetailId.value = id; currentView.value = 'anniversaries' }

async function refreshVisibleHolidayCalendar(force: boolean) {
  const years = visibleHolidayYears.value
  if (!years.length) return
  const requestId = ++holidayRefreshRequestId
  holidayByDate.value = { ...holidayByDate.value, ...getCachedHolidayCalendar(years) }
  const refreshed = await refreshHolidayCalendar(years, force)
  if (requestId !== holidayRefreshRequestId || !session.value) return
  holidayByDate.value = { ...holidayByDate.value, ...refreshed }
}

async function loadLastTaskCategory() {
  try {
    const categoryId = await getLastTaskCategory()
    lastTaskCategoryId.value = categoryId && categories.value.some(category => category.id === categoryId)
      ? categoryId
      : categories.value[0]?.id ?? null
  } catch {
    lastTaskCategoryId.value = categories.value[0]?.id ?? null
  }
}

async function rememberLastTaskCategory(categoryId: string | null) {
  if (!categoryId || !categories.value.some(category => category.id === categoryId)) return
  try {
    lastTaskCategoryId.value = await saveLastTaskCategory(categoryId)
  } catch (error) {
    showNotice(messageOf(error), 'error')
  }
}

async function loadLastTaskPriority() {
  try {
    const priority = await getLastTaskPriority()
    lastTaskPriority.value = priority && priorityOptions.some(option => option.value === priority)
      ? priority
      : 'not_urgent_not_important'
  } catch {
    lastTaskPriority.value = 'not_urgent_not_important'
  }
}

async function rememberLastTaskPriority(priority: Priority) {
  try {
    lastTaskPriority.value = await saveLastTaskPriority(priority)
  } catch (error) {
    showNotice(messageOf(error), 'error')
  }
}

function scheduleMidnightRefresh() {
  window.clearTimeout(midnightRefreshTimer)
  if (!session.value) return
  const now = new Date()
  const nextDay = new Date(now)
  nextDay.setHours(24, 0, 1, 0)
  midnightRefreshTimer = window.setTimeout(() => {
    todayDate.value = todayString()
    if (currentView.value === 'month') void refreshCalendarAnniversaries()
    void refreshData().then(() => reminderScheduler?.sync()).catch(error => showNotice(messageOf(error), 'error'))
    scheduleMidnightRefresh()
  }, Math.max(1000, nextDay.getTime() - now.getTime()))
}

function startReminderScheduler() {
  reminderScheduler?.stop()
  if (!session.value) return
  reminderScheduler = createTaskReminderScheduler(session.value.id, message => showNotice(message, 'error'), setReminderPermission)
  reminderScheduler.start()
}

async function handleLogout() {
  brandMenuOpen.value = false
  closeSidebarTooltip()
  notificationCenter.value?.closePopover()
  window.clearTimeout(midnightRefreshTimer)
  reminderScheduler?.stop()
  reminderScheduler = null
  await logoutUser()
  dataRequestId += 1
  session.value = null
  showCompletedByView.value = { all: false, week: false, month: false }
  tasks.value = []
  categories.value = []
  holidayRefreshRequestId += 1
  holidayByDate.value = {}
  lastTaskCategoryId.value = null
  lastTaskPriority.value = 'not_urgent_not_important'
  authForm.password = ''
}

async function handleShowCompleted() {
  const view = activeTaskView.value
  if (!session.value || !view || savingShowCompleted.value) return
  savingShowCompleted.value = true
  try {
    const saved = await saveShowCompleted(view, !showCompleted.value)
    const nextShowCompletedByView = { ...showCompletedByView.value, [view]: saved }
    showCompletedByView.value = nextShowCompletedByView
    session.value = { ...session.value, showCompletedByView: nextShowCompletedByView }
    await refreshData()
  } catch (error) {
    showNotice(messageOf(error), 'error')
  } finally {
    savingShowCompleted.value = false
  }
}

function openBrandMenuView(view: 'categories' | 'about' | 'sync') {
  currentView.value = view
  brandMenuOpen.value = false
}

function closeBrandMenuOnOutsideClick(event: MouseEvent) {
  if (!(event.target instanceof Node)) return
  if (!brandMenu.value?.contains(event.target) && !brandMenuTrigger.value?.contains(event.target)) brandMenuOpen.value = false
}

function toggleSidebar() {
  if (!sidebarDesktop.value) return
  sidebarCollapsed.value = !sidebarCollapsed.value
  closeSidebarTooltip()
  brandMenuOpen.value = false
  notificationCenter.value?.closePopover()
  closeMonthOverflow()
  try {
    localStorage.setItem(SIDEBAR_STORAGE_KEY, String(sidebarCollapsed.value))
  } catch {
    // 本地偏好写入失败不影响本次切换。
  }
}

function handleSidebarResize() {
  sidebarDesktop.value = window.innerWidth > 700
  closeSidebarTooltip()
  brandMenuOpen.value = false
}

function closeSidebarOnEscape(event: KeyboardEvent) {
  if (event.key !== 'Escape') return
  closeSidebarTooltip()
  if (brandMenuOpen.value) {
    brandMenuOpen.value = false
    brandMenuTrigger.value?.focus()
    closeSidebarTooltip()
  }
  notificationCenter.value?.closePopover()
}

function closeSidebarTooltip() {
  window.clearTimeout(sidebarTooltipTimer)
  sidebarTooltipTrigger?.removeAttribute('aria-describedby')
  sidebarTooltipTrigger = null
  sidebarTooltip.value = ''
}

function showSidebarTooltip(event: PointerEvent | FocusEvent) {
  if (!sidebarCompact.value || !(event.target instanceof Element)) return
  const labelElement = event.target.closest<HTMLElement>('[data-sidebar-label]')
  if (!labelElement) return
  const trigger = labelElement instanceof HTMLButtonElement ? labelElement : labelElement.querySelector('button')
  if (!trigger || (sidebarTooltipTrigger === trigger && event.type !== 'focusin')) return
  closeSidebarTooltip()
  sidebarTooltipTrigger = trigger
  const reveal = () => {
    if (!sidebarCompact.value || sidebarTooltipTrigger !== trigger || !trigger.isConnected) return
    const rect = trigger.getBoundingClientRect()
    const sidebarRight = trigger.closest('.sidebar')?.getBoundingClientRect().right ?? rect.right
    sidebarTooltip.value = labelElement.dataset.sidebarLabel || ''
    sidebarTooltipStyle.value = {
      left: `${Math.min(sidebarRight + 8, window.innerWidth - 188)}px`,
      top: `${Math.max(24, Math.min(rect.top + rect.height / 2, window.innerHeight - 24))}px`
    }
    trigger.setAttribute('aria-describedby', 'sidebar-tooltip')
  }
  if (event.type === 'focusin') reveal()
  else sidebarTooltipTimer = window.setTimeout(reveal, 150)
}

function leaveSidebarTooltip(event: PointerEvent | FocusEvent) {
  if (!(event.target instanceof Element)) return
  const labelElement = event.target.closest('[data-sidebar-label]')
  if (event.relatedTarget instanceof Node && labelElement?.contains(event.relatedTarget)) return
  closeSidebarTooltip()
}

async function toggleBrandMenu() {
  closeSidebarTooltip()
  brandMenuOpen.value = !brandMenuOpen.value
  if (!brandMenuOpen.value || !brandMenuTrigger.value) return
  notificationCenter.value?.closePopover()
  const rect = brandMenuTrigger.value.getBoundingClientRect()
  const width = Math.min(244, window.innerWidth - 24)
  const left = sidebarCompact.value ? rect.right + 12 : rect.left
  brandMenuStyle.value = { width: `${width}px`, left: `${Math.max(12, Math.min(left, window.innerWidth - width - 12))}px`, top: '12px', visibility: 'hidden' }
  await nextTick()
  if (!brandMenuOpen.value || !brandMenu.value) return
  const height = brandMenu.value.getBoundingClientRect().height
  const top = sidebarCompact.value ? rect.top : rect.bottom + 9
  brandMenuStyle.value = { ...brandMenuStyle.value, top: `${Math.max(12, Math.min(top, window.innerHeight - height - 12))}px`, visibility: 'visible' }
}

async function refreshAndSync() {
  const ownerId = session.value?.id
  if (!ownerId || sidebarRefreshing.value) return
  sidebarRefreshing.value = true
  try {
    if (!await resetCurrentDate()) return
    if (appDisposed || session.value?.id !== ownerId) return
    const version = syncStateVersion
    const status = await getSyncStatus()
    if (appDisposed || session.value?.id !== ownerId) return
    if (version === syncStateVersion) syncStatus.value = status
    if (!status.configured) throw new Error('尚未配置同步服务，已刷新本机数据')
    if (status.initializing) throw new Error('首次上传尚未完成，请到账号与同步中继续')
    if (!status.bound) throw new Error('尚未绑定同步账号，已刷新本机数据')
    const result = await nowSync()
    if (appDisposed || session.value?.id !== ownerId) return
    if (!result.bound || result.initializing || result.needsReauth || result.error) {
      throw new Error(result.error || '同步账号状态已变化，请检查绑定状态')
    }
    if (version === syncStateVersion) acceptSyncState(result)
    if (await refreshAfterSync() && !appDisposed && session.value?.id === ownerId) showNotice('数据同步完成')
  } catch (error) {
    if (!appDisposed && session.value?.id === ownerId) showNotice(`同步未完成：${messageOf(error)}`, 'error')
  } finally { sidebarRefreshing.value = false }
}

async function resetCurrentDate() {
  const currentDate = todayString()
  todayDate.value = currentDate
  weekAnchor.value = currentDate
  monthAnchor.value = currentDate
  try {
    await refreshData()
    void refreshVisibleHolidayCalendar(true)
    return true
  } catch (error) {
    showNotice(messageOf(error), 'error')
    return false
  }
}

function resizeNotesEditor(options?: { keepCaretVisible?: boolean }) {
  const el = notesTextarea.value
  if (!el) return
  // border-box 下 scrollHeight 不含边框，补回上下边框高度
  const border = el.offsetHeight - el.clientHeight
  // 长文输入时全程不复位，避免高度反复回落到最小行高导致弹窗主体滚动位置抖动
  if (el.scrollHeight <= el.clientHeight) el.style.height = 'auto'
  el.style.height = `${Math.ceil(el.scrollHeight) + border}px`
  const body = taskModalBody.value
  if (!options?.keepCaretVisible || !body) return
  const overflow = el.getBoundingClientRect().bottom - body.getBoundingClientRect().bottom
  if (overflow > 0) body.scrollTop += overflow
}

function handleNotesEditorResize() { resizeNotesEditor() }

async function openTaskModal(categoryId?: string | null, item?: Task, date?: string) {
  taskAutoSaveSuspended.value = true
  taskDraftDirty.value = false
  const occurrence = item ? parseOccurrenceId(item.id) : null
  editingOccurrence.value = occurrence ? { source: tasks.value.find(task => task.id === occurrence.sourceId) || item!, date: occurrence.date } : null
  taskDraftStatus.value = item?.status || 'todo'
  taskProgress.value = item?.progress ?? 0
  persistedProgress.value = taskProgress.value
  progressSaving.value = false
  const defaultCategoryId = categoryId ?? (lastTaskCategoryId.value && categories.value.some(category => category.id === lastTaskCategoryId.value) ? lastTaskCategoryId.value : categories.value[0]?.id ?? null)
  Object.assign(taskDraft, item ? { id: item.id, title: item.title, categoryId: item.categoryId, plannedDate: item.plannedDate, plannedTime: item.plannedTime, plannedEndTime: item.plannedEndTime, scheduleKind: item.scheduleKind, priority: item.priority, repeatRule: item.repeatRule, occurrenceOverrides: item.occurrenceOverrides, reminderOffsets: [...item.reminderOffsets], parentTaskId: item.parentTaskId, failureReason: item.failureReason, notes: item.notes } : { id: undefined, title: '', categoryId: defaultCategoryId, plannedDate: date ?? null, plannedTime: null, plannedEndTime: null, scheduleKind: 'all_day', priority: lastTaskPriority.value, repeatRule: '{"kind":"none"}', occurrenceOverrides: '{}', reminderOffsets: [], parentTaskId: null, failureReason: null, notes: '' })
  Object.assign(repeatDraft, parseRepeatRule(taskDraft.repeatRule))
  const parentTaskId = editingOccurrence.value?.source.id || item?.id
  childDrafts.value = parentTaskId ? await listTaskChildren(parentTaskId, editingOccurrence.value?.date ?? null) : []
  deletedChildIds.value = []
  persistedChildIds.value = new Set(childDrafts.value.map(child => child.id))
  priorityOpen.value = false
  categoryMenuOpen.value = false
  completeChildrenConfirmOpen.value = false
  childCountForCompletion.value = 0
  reminderOpen.value = false
  reminderPermissionGuideOpen.value = false
  taskModalOpen.value = true
  taskSaveError.value = ''
  await nextTick()
  resizeNotesEditor()
  taskAutoSaveSuspended.value = false
}

async function toggleTaskStatusFromModal() {
  if (editingRepeatRule.value || savingTask.value || updatingTaskStatus.value) return
  const nextStatus: Task['status'] = taskDraftStatus.value === 'todo' ? 'done' : 'todo'
  if (!await persistTaskDraft(false)) return
  if (!taskDraft.id || nextStatus === 'todo') {
    if (await applyTaskStatusFromModal(nextStatus) && nextStatus === 'done') closeTaskModal()
    return
  }
  const childCount = effectiveChildDrafts.value.length
  if (childCount < 2) {
    if (await applyTaskStatusFromModal('done', true)) closeTaskModal()
    return
  }
  childCountForCompletion.value = childCount
  completeChildrenConfirmOpen.value = true
}

async function confirmTaskCompletion() {
  if (!taskDraft.id || savingTask.value || updatingTaskStatus.value) return
  if (await applyTaskStatusFromModal('done', true)) {
    cancelTaskCompletion()
    closeTaskModal()
  }
}

async function applyTaskStatusFromModal(nextStatus: Task['status'], completeChildren = false) {
  if (!taskDraft.id || savingTask.value || updatingTaskStatus.value) return false
  const previousStatus = taskDraftStatus.value
  const parentId = editingOccurrence.value?.source.id ?? taskDraft.id
  const persistedChildIds = completeChildren
    ? new Set(tasks.value.filter(task => task.parentTaskId === parentId).map(task => task.id))
    : null
  updatingTaskStatus.value = true
  try {
    if (editingOccurrence.value) {
      const childDoneIds = completeChildren
        ? [...persistedChildIds!]
        : nextStatus === 'todo' ? [] : undefined
      await saveOccurrenceStatus(editingOccurrence.value.source, editingOccurrence.value.date, nextStatus, null, childDoneIds)
    } else if (completeChildren) await completeTaskWithChildren(taskDraft.id)
    else await setTaskStatus(taskDraft.id, nextStatus, null)
    if (persistedChildIds) {
      const completedAt = Date.now()
      childDrafts.value = childDrafts.value.map(child => persistedChildIds.has(child.id) && child.status !== 'done' ? { ...child, status: 'done', completedAt, updatedAt: completedAt } : child)
    } else if (nextStatus === 'todo' && (previousStatus === 'done' || editingOccurrence.value)) {
      const updatedAt = Date.now()
      childDrafts.value = childDrafts.value.map(child => ({ ...child, status: 'todo', failureReason: null, completedAt: null, updatedAt }))
    }
    taskDraftStatus.value = nextStatus
    if (nextStatus === 'done') { taskProgress.value = 100; persistedProgress.value = 100 }
    else if (nextStatus === 'todo' && previousStatus === 'done') { taskProgress.value = 0; persistedProgress.value = 0 }
    if (nextStatus !== 'failed') taskDraft.failureReason = null
    await refreshData()
    void reminderScheduler?.sync()
    return true
  } catch (error) {
    showNotice(messageOf(error), 'error')
    return false
  } finally {
    updatingTaskStatus.value = false
  }
}

async function markTaskFailed() {
  if (!taskDraft.id || editingRepeatRule.value || taskDraftStatus.value === 'failed' || savingTask.value || updatingTaskStatus.value) return
  await applyTaskStatusFromModal('failed')
}

async function persistTaskDraft(rememberPriority = true, showValidation = true) {
  if (savingTask.value) { taskAutoSaveQueued.value = true; return false }
  if (!taskDraft.title) {
    if (showValidation) showNotice('请输入事项名称', 'error')
    return false
  }
  if (!taskDraft.parentTaskId && !taskDraft.categoryId) {
    if (showValidation) showNotice('请先创建分类，再添加事项', 'error')
    return false
  }
  savingTask.value = true
  taskSaveError.value = ''
  let childrenSynced = false
  try {
    if (taskDraft.scheduleKind === 'range' && (!taskDraft.plannedTime || !taskDraft.plannedEndTime || taskDraft.plannedTime >= taskDraft.plannedEndTime)) throw new Error('时间段的结束时间必须晚于开始时间')
    const taskInput = { ...taskDraft, categoryId: taskDraft.categoryId || null, plannedDate: taskDraft.plannedDate || null, plannedTime: taskDraft.scheduleKind === 'all_day' ? null : taskDraft.plannedTime || null, plannedEndTime: taskDraft.scheduleKind === 'range' ? taskDraft.plannedEndTime || null : null, reminderOffsets: canSetReminder.value ? [...taskDraft.reminderOffsets] : [], repeatRule: JSON.stringify(repeatDraft), failureReason: taskDraftStatus.value === 'failed' ? taskDraft.failureReason : null }
    const saved = editingOccurrence.value ? await saveOccurrence(editingOccurrence.value.source, editingOccurrence.value.date, taskInput, taskDraftStatus.value) : await saveTask(taskInput)
    taskAutoSaveSuspended.value = true
    if (!editingOccurrence.value) taskDraft.id = saved.id
    const invalidChild = childDrafts.value.find(item => persistedChildIds.value.has(item.id) && !item.title.trim() && !deletedChildIds.value.includes(item.id))
    if (invalidChild) throw new Error('请填写子事项标题，或删除该子事项')
    const syncingChildren = effectiveChildDrafts.value
    const syncingChildOrder = new Map(syncingChildren.map((item, index) => [item.id, index]))
    const savedChildren = await syncTaskChildren({ parentTaskId: saved.id, occurrenceDate: editingOccurrence.value?.date ?? null, children: syncingChildren.map((item, index) => ({ ...(persistedChildIds.value.has(item.id) ? { id: item.id } : {}), title: item.title, status: item.status === 'done' ? 'done' : 'todo', sortOrder: index })), deletedIds: deletedChildIds.value })
    await rememberLastTaskCategory(taskInput.categoryId)
    if (rememberPriority) await rememberLastTaskPriority(taskInput.priority)
    childrenSynced = true
    // 保存等待期间新增的草稿也要保留，包括已经输入标题的子事项。
    const hasUnsavedChildren = childDrafts.value.some(item => !persistedChildIds.value.has(item.id) && !syncingChildOrder.has(item.id) && !deletedChildIds.value.includes(item.id))
    const savedChildrenByOrder = new Map(savedChildren.map(item => [item.sortOrder, item]))
    // 按当前草稿顺序回填，保留 Enter 在中间插入的空白行。
    childDrafts.value = childDrafts.value.map(item => savedChildrenByOrder.get(syncingChildOrder.get(item.id) ?? -1) || item)
    persistedChildIds.value = new Set(savedChildren.map(child => child.id))
    deletedChildIds.value = []
    taskAutoSaveSuspended.value = false
    taskDraftDirty.value = hasUnsavedChildren
    await refreshData()
    if (!editingOccurrence.value && taskDraft.id) {
      const latest = tasks.value.find(item => item.id === taskDraft.id)
      if (latest) { taskProgress.value = latest.progress; persistedProgress.value = latest.progress }
    }
    void reminderScheduler?.sync()
    return true
  } catch (error) {
    taskAutoSaveSuspended.value = false
    taskSaveError.value = messageOf(error)
    showNotice(taskSaveError.value, 'error')
    return childrenSynced
  } finally {
    savingTask.value = false
  }
}

async function flushTaskDraftSave() {
  if (!taskModalOpen.value || taskAutoSaveSuspended.value || !taskDraftDirty.value) return
  await persistTaskDraft(true, false)
}
function flushTaskDraftOnWindowBlur() { void flushTaskDraftSave() }
function retryTaskAutoSave() { taskSaveError.value = ''; taskDraftDirty.value = true; void flushTaskDraftSave() }
async function saveTaskForm() {
  taskDraftDirty.value = true
  await flushTaskDraftSave()
}

async function deleteTaskFromModal() {
  if (!taskDraft.id || !window.confirm('确定删除这个事项吗？')) return
  try {
    if (editingOccurrence.value) await saveOccurrence(editingOccurrence.value.source, editingOccurrence.value.date, editingOccurrence.value.source, undefined, { deleted: true })
    else await removeTask(taskDraft.id)
    taskModalOpen.value = false
    await refreshData()
    void reminderScheduler?.sync()
    showNotice('事项已删除')
  } catch (error) {
    showNotice(messageOf(error), 'error')
  }
}

async function toggleItem(item: Task) {
  try {
    const occurrence = parseOccurrenceId(item.id)
    if (occurrence) {
      const source = tasks.value.find(task => task.id === occurrence.sourceId)
      if (!source) return
      const overrides = parseOverrides(source)
      const nextStatus: Task['status'] = item.status === 'todo' ? 'done' : 'todo'
      overrides[occurrence.date] = { ...overrides[occurrence.date], status: nextStatus, failureReason: null }
      await saveTask({ ...source, occurrenceOverrides: JSON.stringify(overrides) })
    } else await setTaskStatus(item.id, item.status === 'todo' ? 'done' : 'todo')
    await refreshData()
    void reminderScheduler?.sync()
  } catch (error) {
    showNotice(messageOf(error), 'error')
  }
}

function openCategoryModal(item?: Category) {
  Object.assign(categoryDraft, item ? { id: item.id, name: item.name, color: item.color, icon: item.icon, sortOrder: item.sortOrder } : { id: undefined, name: '', color: colors[categories.value.length % colors.length], icon: 'briefcase-business', sortOrder: categories.value.length })
  categoryModalOpen.value = true
}

async function saveCategoryForm() {
  if (!categoryDraft.name || savingCategory.value) return
  savingCategory.value = true
  try {
    await saveCategory({ ...categoryDraft })
    categoryModalOpen.value = false
    await refreshData()
    showNotice('分类已保存')
  } catch (error) {
    showNotice(messageOf(error), 'error')
  } finally {
    savingCategory.value = false
  }
}

async function deleteCategory(category: Category) {
  if (!window.confirm(`删除“${category.name}”后，关联事项将变为未分类。是否继续？`)) return
  try {
    await removeCategory(category.id)
    if (lastTaskCategoryId.value === category.id) lastTaskCategoryId.value = categories.value.find(item => item.id !== category.id)?.id ?? null
    await refreshData()
    showNotice('分类已删除，关联事项已保留')
  } catch (error) {
    showNotice(messageOf(error), 'error')
  }
}

async function dropOnDate(date: string) {
  if (!draggedTaskId.value) return
  try {
    const occurrence = parseOccurrenceId(draggedTaskId.value)
    if (occurrence) {
      const source = tasks.value.find(item => item.id === occurrence.sourceId)
      if (!source) return
      const overrides = parseOverrides(source)
      overrides[occurrence.date] = { ...overrides[occurrence.date], deleted: true, plannedDate: date }
      await saveTask({ ...source, occurrenceOverrides: JSON.stringify(overrides) })
    } else await rescheduleTask(draggedTaskId.value, date)
    await refreshData()
    void reminderScheduler?.sync()
  } catch (error) {
    showNotice(messageOf(error), 'error')
  } finally {
    draggedTaskId.value = null
  }
}

async function dropOnGroup(categoryId: string) {
  try {
    const occurrence = draggedTaskId.value ? parseOccurrenceId(draggedTaskId.value) : null
    if (occurrence) {
      const source = tasks.value.find(task => task.id === occurrence.sourceId)
      if (!source) return
      await saveOccurrence(source, occurrence.date, { ...source, categoryId })
    } else {
      const item = tasks.value.find(task => task.id === draggedTaskId.value)
      if (!item) return
      await saveTask({ id: item.id, title: item.title, categoryId, plannedDate: item.plannedDate, plannedTime: item.plannedTime, plannedEndTime: item.plannedEndTime, scheduleKind: item.scheduleKind, priority: item.priority, repeatRule: item.repeatRule, occurrenceOverrides: item.occurrenceOverrides, reminderOffsets: item.reminderOffsets, parentTaskId: item.parentTaskId, failureReason: item.failureReason, notes: item.notes })
    }
    await rememberLastTaskCategory(categoryId)
    await refreshData()
    void reminderScheduler?.sync()
  } catch (error) {
    showNotice(messageOf(error), 'error')
  } finally {
    draggedTaskId.value = null
  }
}

async function handleUpdate() {
  if (checkingUpdate.value || !notificationCenter.value) return
  checkingUpdate.value = true
  updateStatus.value = '正在连接更新通道…'
  try {
    const result = await notificationCenter.value.checkForUpdate(true)
    if (!result) return
    version.value = result.currentVersion
    updateStatus.value = result.update ? `发现新版本 ${result.update.version}` : '当前已经是最新版本'
  } catch (error) {
    updateStatus.value = `检查失败：${formatUpdateError(error)}`
  } finally {
    checkingUpdate.value = false
  }
}

function openBackupModal(mode: 'export' | 'restore') {
  backupMode.value = mode
  backupPassword.value = ''
  backupPasswordConfirmation.value = ''
  backupError.value = ''
  backupModalOpen.value = true
}

function closeBackupModal() {
  if (backupInProgress.value) return
  backupModalOpen.value = false
}

async function submitBackup() {
  if (backupInProgress.value) return
  if (backupPassword.value.length < 8) {
    backupError.value = '备份密码至少需要 8 位'
    return
  }
  if (backupMode.value === 'export' && backupPassword.value !== backupPasswordConfirmation.value) {
    backupError.value = '两次输入的备份密码不一致'
    return
  }
  backupInProgress.value = true
  backupError.value = ''
  try {
    const result = backupMode.value === 'export'
      ? await exportEncryptedBackup(backupPassword.value)
      : await restoreEncryptedBackup(backupPassword.value)
    if (!result) return
    backupModalOpen.value = false
    if (backupMode.value === 'restore') {
      showNotice('数据已恢复，正在重新载入应用')
      window.setTimeout(() => window.location.reload(), 450)
      return
    }
    showNotice('加密备份已导出')
  } catch (error) {
    backupError.value = messageOf(error)
  } finally {
    backupInProgress.value = false
  }
}

function tasksForDate(date: string) {
  return resolveTasksForDate(visibleTasks.value, date).filter(item => showCompleted.value || item.status === 'todo').sort((left, right) => {
    const statusOrder = compareTaskStatus(left, right)
    if (statusOrder) return statusOrder

    // 完成和失败仍置底，组内先排具体时间，再按四象限优先级排序。
    const leftTime = left.plannedTime || ''
    const rightTime = right.plannedTime || ''
    if (Boolean(leftTime) !== Boolean(rightTime)) return leftTime ? -1 : 1
    if (leftTime !== rightTime) return leftTime < rightTime ? -1 : 1
    return (taskPriorityOrder.get(left.priority) ?? priorityOptions.length) - (taskPriorityOrder.get(right.priority) ?? priorityOptions.length)
  })
}
function compareTaskStatus(left: Task, right: Task) { return Number(left.status !== 'todo') - Number(right.status !== 'todo') }
function taskDisplayState(item: Task): TaskDisplayState {
  if (item.status === 'done' || item.status === 'failed') return item.status
  return taskProgressPercent(item) > 0 ? 'doing' : 'todo'
}
function taskProgressPercent(item: Task) { return Math.min(100, Math.max(0, Math.round(Number(item.progress) || 0))) }
function scheduleTaskDescription(item: Task) {
  const priority = taskPriorityOptions.get(item.priority)?.label || '未设置优先级'
  const state = taskDisplayState(item)
  const status = state === 'done' ? '已完成' : state === 'failed' ? '已失败' : state === 'doing' ? `进行中，进度 ${taskProgressPercent(item)}%` : '待完成'
  const time = item.plannedTime
    ? item.scheduleKind === 'range' && item.plannedEndTime ? `${item.plannedTime} 至 ${item.plannedEndTime}` : item.plannedTime
    : item.scheduleKind === 'all_day' ? '全天' : '未设置时间'
  return `${item.title}，${priority}，${status}，${item.plannedDate || '未安排日期'}，${time}`
}
async function openMonthOverflow(date: string, event: MouseEvent | FocusEvent) {
  const trigger = event.currentTarget
  if (!(trigger instanceof HTMLElement)) return
  keepMonthOverflowOpen()
  monthOverflowDate.value = date
  monthOverflowTrigger = trigger
  const dayWidth = trigger.closest('.month-day')?.getBoundingClientRect().width || trigger.getBoundingClientRect().width
  const width = Math.min(Math.max(dayWidth - 14, 220), 320, window.innerWidth - 24)
  monthOverflowStyle.value = { width: `${width}px`, top: '12px', left: '12px', visibility: 'hidden' }
  await nextTick()
  if (monthOverflowTrigger !== trigger || !monthOverflowPanel.value) return
  const triggerRect = trigger.getBoundingClientRect()
  const panelHeight = monthOverflowPanel.value.getBoundingClientRect().height
  const margin = 12
  const gap = 6
  const left = Math.min(Math.max(triggerRect.left, margin), window.innerWidth - width - margin)
  const below = triggerRect.bottom + gap
  const above = triggerRect.top - panelHeight - gap
  const top = below + panelHeight <= window.innerHeight - margin ? below : Math.max(margin, above)
  monthOverflowStyle.value = { width: `${width}px`, top: `${top}px`, left: `${left}px`, visibility: 'visible' }
}
function keepMonthOverflowOpen() { window.clearTimeout(monthOverflowCloseTimer) }
function scheduleMonthOverflowClose() { window.clearTimeout(monthOverflowCloseTimer); monthOverflowCloseTimer = window.setTimeout(closeMonthOverflow, 140) }
function closeMonthOverflow() { window.clearTimeout(monthOverflowCloseTimer); monthOverflowDate.value = null; monthOverflowTrigger = null; monthOverflowStyle.value = {} }
function closeMonthOverflowOnOutsideClick(event: MouseEvent) {
  if (!(event.target instanceof Node) || monthOverflowPanel.value?.contains(event.target) || monthOverflowTrigger?.contains(event.target)) return
  closeMonthOverflow()
}
function closeMonthOverflowOnEscape(event: KeyboardEvent) { if (event.key === 'Escape') closeMonthOverflow() }
function closeTaskModalOnEscape(event: KeyboardEvent) { if (event.key === 'Escape' && taskModalOpen.value && !timeOpen.value && !reminderOpen.value && !repeatOpen.value && !completeChildrenConfirmOpen.value) closeTaskModal() }
function closeMonthOverflowOnScroll(event: Event) { if (!(event.target instanceof Node) || !monthOverflowPanel.value?.contains(event.target)) closeMonthOverflow() }
function openTaskFromMonthOverflow(item: Task) { closeMonthOverflow(); openTaskModal(undefined, item) }
function categoryTaskCount(categoryId: string) { return tasks.value.filter(item => item.categoryId === categoryId).length }
function taskSummary(item: Task) { return [item.plannedDate ? item.plannedDate.slice(5).replace('-', '月') + '日' : '未安排日期', item.plannedTime || '', item.notes ? '有备注' : ''].filter(Boolean).join(' · ') }
function clearFilters() { search.value = ''; rangeStart.value = ''; rangeEnd.value = ''; refreshData() }
function closeTaskModal() { void flushTaskDraftSave(); taskModalOpen.value = false; priorityOpen.value = false; categoryMenuOpen.value = false; completeChildrenConfirmOpen.value = false; childCountForCompletion.value = 0; timeOpen.value = false; reminderOpen.value = false; reminderPermissionGuideOpen.value = false; repeatOpen.value = false; endChildDrag() }
function closeTaskMenusOnOutsideClick(event: MouseEvent) { if (!(event.target instanceof Element)) return; if (!event.target.closest('.priority-trigger, .priority-menu')) priorityOpen.value = false; if (!event.target.closest('.task-category-trigger, .task-category-menu')) categoryMenuOpen.value = false }
function handleTaskModalBlankClick(event: MouseEvent) { if (!(event.target instanceof Element)) return; if (!event.target.closest('input, textarea, select, button, a, [draggable="true"]')) void flushTaskDraftSave() }
function cancelTaskCompletion() { if (updatingTaskStatus.value) return; completeChildrenConfirmOpen.value = false; childCountForCompletion.value = 0 }
async function saveOccurrence(source: Task, date: string, input: TaskInput, status?: Task['status'], patch: { deleted?: boolean; plannedDate?: string | null } = {}) {
  const latest = tasks.value.find(task => task.id === source.id) ?? source
  const overrides = parseOverrides(latest)
  const existingPlannedDate = overrides[date]?.plannedDate
  const plannedDate = patch.plannedDate !== undefined ? patch.plannedDate : input.plannedDate !== latest.plannedDate ? input.plannedDate : existingPlannedDate
  overrides[date] = { ...overrides[date], title: input.title, categoryId: input.categoryId, plannedTime: input.plannedTime, plannedEndTime: input.plannedEndTime, scheduleKind: input.scheduleKind, priority: input.priority, reminderOffsets: input.reminderOffsets, notes: input.notes, ...(plannedDate !== undefined ? { plannedDate } : {}), ...patch, ...(status !== undefined ? { status, failureReason: status === 'failed' ? input.failureReason : null } : {}) }
  const saved = await saveTask({ ...latest, occurrenceOverrides: JSON.stringify(overrides) })
  if (editingOccurrence.value?.source.id === source.id) editingOccurrence.value = { ...editingOccurrence.value, source: saved }
  return saved
}
async function saveOccurrenceStatus(source: Task, date: string, status: Task['status'], failureReason: string | null, childDoneIds?: string[]) {
  const latest = tasks.value.find(task => task.id === source.id) ?? source
  const overrides = parseOverrides(latest)
  const previousStatus = overrides[date]?.status
  const next = { ...overrides[date], status, failureReason: status === 'failed' ? failureReason?.trim() || null : null }
  if (status === 'done') next.progress = 100
  else if (status === 'todo' && previousStatus === 'done') next.progress = 0
  if (childDoneIds !== undefined) {
    if (childDoneIds.length) next.childDoneIds = childDoneIds
    else delete next.childDoneIds
  }
  overrides[date] = next
  const saved = await saveTask({ ...latest, occurrenceOverrides: JSON.stringify(overrides) })
  if (editingOccurrence.value?.source.id === source.id) editingOccurrence.value = { ...editingOccurrence.value, source: saved }
  return saved
}
async function saveOccurrenceProgress(source: Task, date: string, progress: number) {
  const latest = tasks.value.find(task => task.id === source.id) ?? source
  const overrides = parseOverrides(latest)
  overrides[date] = { ...overrides[date], progress }
  const saved = await saveTask({ ...latest, occurrenceOverrides: JSON.stringify(overrides) })
  if (editingOccurrence.value?.source.id === source.id) editingOccurrence.value = { ...editingOccurrence.value, source: saved }
  return saved
}
function selectProgressInput(event: FocusEvent) {
  if (event.target instanceof HTMLInputElement) event.target.select()
}
function previewProgress(event: Event) {
  const value = Number((event.target as HTMLInputElement).value)
  if (Number.isFinite(value) && !progressInputLocked.value) taskProgress.value = Math.min(100, Math.max(0, Math.round(value)))
}
async function commitProgressInput(event: Event) {
  const input = event.target as HTMLInputElement
  if (progressInputLocked.value) { input.value = String(displayedProgress.value); return }
  if (!input.value.trim()) { input.value = String(displayedProgress.value); return }
  const raw = Number(input.value)
  const value = Number.isFinite(raw) ? Math.min(100, Math.max(0, Math.round(raw))) : displayedProgress.value
  input.value = String(value)
  if (value >= 100) {
    if (!await applyTaskStatusFromModal('done')) input.value = String(displayedProgress.value)
    return
  }
  progressSaving.value = true
  try {
    if (editingOccurrence.value) await saveOccurrenceProgress(editingOccurrence.value.source, editingOccurrence.value.date, value)
    else if (taskDraft.id) await setTaskProgress(taskDraft.id, value)
    taskProgress.value = value
    persistedProgress.value = value
    await refreshData()
  } catch (error) {
    taskProgress.value = persistedProgress.value
    input.value = String(displayedProgress.value)
    showNotice(messageOf(error), 'error')
  } finally {
    progressSaving.value = false
  }
}
function chooseRepeat(kind: RepeatRule['kind']) { repeatDraft.kind = kind; if (!repeatDraft.endMode) repeatDraft.endMode = 'never' }
function applyRepeat() { taskDraft.repeatRule = JSON.stringify(repeatDraft); repeatOpen.value = false; void flushTaskDraftSave() }
function addChildDraft(afterId?: string) {
  const now = Date.now()
  const child = { id: crypto.randomUUID(), title: '', categoryId: null, categoryName: null, categoryColor: null, categoryIcon: null, plannedDate: null, plannedTime: null, plannedEndTime: null, scheduleKind: 'all_day' as const, priority: 'not_urgent_not_important' as const, repeatRule: '{"kind":"none"}', occurrenceOverrides: '{}', reminderOffsets: [], sortOrder: childDrafts.value.length, parentTaskId: editingOccurrence.value?.source.id || taskDraft.id || null, status: 'todo' as const, progress: 0, failureReason: null, notes: '', createdAt: now, completedAt: null, updatedAt: now }
  const index = afterId ? childDrafts.value.findIndex(item => item.id === afterId) : -1
  const insertionIndex = index >= 0 ? index + 1 : childDrafts.value.length
  childDrafts.value.splice(insertionIndex, 0, child)
  void nextTick(() => {
    const body = taskModalBody.value
    const input = body?.querySelector<HTMLInputElement>(`input[data-subtask-id="${child.id}"]`)
    if (!body || !input || !taskModalOpen.value) return
    input.focus({ preventScroll: true })
    const row = (input.closest('.subtask-row') || input).getBoundingClientRect()
    const bounds = body.getBoundingClientRect()
    // 末尾新增时一并露出添加按钮，方便继续录入。
    const bottom = insertionIndex === childDrafts.value.length - 1 ? body.querySelector('.add-subtask')?.getBoundingClientRect().bottom ?? row.bottom : row.bottom
    if (row.top < bounds.top) body.scrollTop += row.top - bounds.top
    else if (bottom > bounds.bottom) body.scrollTop += bottom - bounds.bottom
  })
}
let childPointerId: number | null = null
let childPointerY = 0

function startChildPointerDrag(id: string, event: PointerEvent) {
  if (event.button !== 0 || savingTask.value || updatingTaskStatus.value) return
  endChildDrag()
  childPointerId = event.pointerId
  childPointerY = event.clientY
  draggedChildId.value = id
  window.addEventListener('pointermove', moveChildPointerDrag, { passive: false })
  window.addEventListener('pointerup', finishChildPointerDrag)
  window.addEventListener('pointercancel', endChildDrag)
  window.addEventListener('blur', endChildDrag)
}

function updateChildPointerTarget() {
  const rows = Array.from(taskModalBody.value?.querySelectorAll<HTMLElement>('.subtask-row') || [])
  const target = rows.find(row => childPointerY <= row.getBoundingClientRect().bottom) || rows[rows.length - 1]
  if (!target) return
  const bounds = target.getBoundingClientRect()
  dragOverChildId.value = target.dataset.childId || null
  childDropAfter.value = childPointerY > bounds.top + bounds.height / 2
}

function moveChildPointerDrag(event: PointerEvent) {
  if (event.pointerId !== childPointerId) return
  event.preventDefault()
  childPointerY = event.clientY
  updateChildPointerTarget()
  scrollChildDrag(event)
}

function finishChildPointerDrag(event: PointerEvent) {
  if (event.pointerId !== childPointerId) return
  const body = taskModalBody.value
  const list = body?.querySelector('.subtask-list')
  const bounds = list?.getBoundingClientRect()
  if (!bounds || event.clientX < bounds.left || event.clientX > bounds.right || event.clientY < bounds.top - 12 || event.clientY > bounds.bottom + 12) return endChildDrag()
  childPointerY = event.clientY
  updateChildPointerTarget()
  if (dragOverChildId.value) dropChild(dragOverChildId.value)
  else endChildDrag()
}

function startChildDrag(id: string, event: DragEvent) {
  if (savingTask.value || updatingTaskStatus.value) return
  draggedChildId.value = id
  dragOverChildId.value = id
  if (event.dataTransfer) {
    event.dataTransfer.effectAllowed = 'move'
    event.dataTransfer.setData('text/plain', id)
  }
}
function dragOverChild(id: string, event: DragEvent) {
  if (!draggedChildId.value || draggedChildId.value === id) return
  const rect = (event.currentTarget as HTMLElement).getBoundingClientRect()
  childDropAfter.value = event.clientY > rect.top + rect.height / 2
  dragOverChildId.value = id
}
function dropChild(targetId: string) {
  const sourceId = draggedChildId.value
  if (!sourceId || sourceId === targetId) return endChildDrag()
  const sourceIndex = childDrafts.value.findIndex(item => item.id === sourceId)
  if (sourceIndex < 0) return endChildDrag()
  const [moved] = childDrafts.value.splice(sourceIndex, 1)
  const newTargetIndex = childDrafts.value.findIndex(item => item.id === targetId)
  if (newTargetIndex >= 0) childDrafts.value.splice(newTargetIndex + (childDropAfter.value ? 1 : 0), 0, moved)
  void flushTaskDraftSave()
  endChildDrag()
}
function scrollChildDrag(event: DragEvent | PointerEvent) {
  const body = taskModalBody.value
  if (!draggedChildId.value || !body || savingTask.value || updatingTaskStatus.value) return stopChildDragScroll()
  event.preventDefault()
  const bounds = body.getBoundingClientRect()
  const edge = Math.min(40, bounds.height / 3)
  childDragScrollSpeed = event.clientY < bounds.top + edge ? -Math.ceil(10 * Math.min(1, (bounds.top + edge - event.clientY) / edge)) : event.clientY > bounds.bottom - edge ? Math.ceil(10 * Math.min(1, (event.clientY - bounds.bottom + edge) / edge)) : 0
  if (!childDragScrollSpeed) return stopChildDragScroll()
  if (childDragScrollFrame === undefined) childDragScrollFrame = window.requestAnimationFrame(stepChildDragScroll)
}
function stepChildDragScroll() {
  childDragScrollFrame = undefined
  const body = taskModalBody.value
  if (!body || !draggedChildId.value || !taskModalOpen.value || savingTask.value || updatingTaskStatus.value) return stopChildDragScroll()
  const previous = body.scrollTop
  body.scrollTop += childDragScrollSpeed
  if (childPointerId !== null) updateChildPointerTarget()
  if (body.scrollTop !== previous && childDragScrollSpeed) childDragScrollFrame = window.requestAnimationFrame(stepChildDragScroll)
}
function stopChildDragScroll() {
  if (childDragScrollFrame !== undefined) window.cancelAnimationFrame(childDragScrollFrame)
  childDragScrollFrame = undefined
  childDragScrollSpeed = 0
}
function leaveChildDragBody(event: DragEvent) {
  if (!(event.relatedTarget instanceof Node) || !taskModalBody.value?.contains(event.relatedTarget)) stopChildDragScroll()
}
function endChildDrag() {
  stopChildDragScroll()
  window.removeEventListener('pointermove', moveChildPointerDrag)
  window.removeEventListener('pointerup', finishChildPointerDrag)
  window.removeEventListener('pointercancel', endChildDrag)
  window.removeEventListener('blur', endChildDrag)
  childPointerId = null
  draggedChildId.value = null
  dragOverChildId.value = null
  childDropAfter.value = false
}
async function toggleChildDraftStatus(subtask: Task) {
  if (savingTask.value || updatingTaskStatus.value) return
  subtask.status = subtask.status === 'done' ? 'todo' : 'done'
  syncTaskDraftStatusWithChildren()
  void flushTaskDraftSave()
}
function syncTaskDraftStatusWithChildren() {
  if (taskDraftStatus.value === 'failed' || !effectiveChildDrafts.value.length) return
  const allDone = effectiveChildDrafts.value.every(item => item.status === 'done')
  if (editingOccurrence.value) {
    if (allDone) taskDraftStatus.value = 'done'
    else if (taskDraftStatus.value === 'done') taskDraftStatus.value = 'todo'
    return
  }
  if (repeatDraft.kind !== 'none') return
  taskDraftStatus.value = allDone ? 'done' : 'todo'
}
function removeChildDraft(id: string) {
  if (persistedChildIds.value.has(id)) deletedChildIds.value = [...deletedChildIds.value, id]
  childDrafts.value = childDrafts.value.filter(item => item.id !== id)
  syncTaskDraftStatusWithChildren()
  void flushTaskDraftSave()
}
function selectTaskCategory(categoryId: string) { taskDraft.categoryId = categoryId; categoryMenuOpen.value = false; void flushTaskDraftSave() }
function selectTaskPriority(priority: Priority) { taskDraft.priority = priority; priorityOpen.value = false; void flushTaskDraftSave() }
function applyTimeSelection(value: TaskTimeSelection) {
  const hadReminderTime = canSetReminder.value
  Object.assign(taskDraft, value)
  if (!canSetReminder.value) taskDraft.reminderOffsets = []
  else if (!hadReminderTime) {
    taskDraft.reminderOffsets = [0]
    void refreshReminderPermission(true)
  }
  timeOpen.value = false
  void flushTaskDraftSave()
}
async function openReminderSheet() {
  if (!canSetReminder.value) return
  try {
    await refreshReminderPermission()
    reminderDraftOffsets.value = [...taskDraft.reminderOffsets]
    reminderOpen.value = true
  } catch (error) {
    showNotice(messageOf(error), 'error')
  }
}
async function refreshReminderPermission(showGuide = false) {
  try {
    setReminderPermission(await getReminderPermission())
  } catch (error) {
    setReminderPermission({ status: 'error', detail: messageOf(error) })
  }
  if (!taskModalOpen.value || !canSetReminder.value || !taskDraft.reminderOffsets.length) return
  if (reminderPermission.value === 'granted') {
    reminderPermissionGuideOpen.value = false
    void reminderScheduler?.sync()
  } else if (showGuide && reminderPermission.value !== 'unsupported') reminderPermissionGuideOpen.value = true
}
async function requestReminderAccess() {
  if (requestingReminderPermission.value) return
  requestingReminderPermission.value = true
  try {
    setReminderPermission(await requestReminderPermission())
    if (reminderPermission.value === 'granted') {
      reminderPermissionGuideOpen.value = false
      void reminderScheduler?.sync()
      showNotice('系统通知已允许，激活通知已提交；展示效果以系统设置为准')
      return
    }
    if (reminderPermission.value === 'unsupported') {
      reminderPermissionGuideOpen.value = false
      showNotice('仅桌面客户端支持系统提醒', 'error')
      return
    }
    reminderPermissionGuideOpen.value = true
  } catch (error) {
    showNotice(messageOf(error), 'error')
  } finally {
    requestingReminderPermission.value = false
  }
}
function setReminderPermission(result: ReminderPermissionResult) {
  reminderPermission.value = result.status
  reminderPermissionDetail.value = result.detail || ''
}
async function toggleReminderEnabled() {
  if (reminderEnabled.value) {
    reminderDraftOffsets.value = []
    return
  }
  reminderDraftOffsets.value = [0]
}
async function openReminderSettings() {
  try {
    await openReminderNotificationSettings()
  } catch (error) {
    showNotice(messageOf(error), 'error')
  }
}
async function sendReminderTest() {
  if (sendingReminderTest.value || reminderPermission.value !== 'granted') return
  sendingReminderTest.value = true
  try {
    await sendReminderTestNotification()
    showNotice('测试通知已提交，请检查系统横幅或通知中心')
  } catch (error) {
    showNotice(messageOf(error), 'error')
  } finally {
    sendingReminderTest.value = false
  }
}
function toggleReminderOffset(offset: number) {
  if (reminderDraftOffsets.value.includes(offset)) reminderDraftOffsets.value = reminderDraftOffsets.value.filter(value => value !== offset)
  else if (reminderDraftOffsets.value.length >= 3) showNotice('最多设置 3 个提醒', 'error')
  else reminderDraftOffsets.value = [...reminderDraftOffsets.value, offset].sort((left, right) => left - right)
}
function saveReminderSettings() {
  taskDraft.reminderOffsets = [...reminderDraftOffsets.value]
  reminderOpen.value = false
  void flushTaskDraftSave()
  if (taskDraft.reminderOffsets.length) void refreshReminderPermission(true)
}
function formatReminderOffset(offset: number) { return offset === 0 ? '准时提醒' : offset >= 60 ? `提前 ${offset / 60} 小时` : `提前 ${offset} 分钟` }
function moveWeek(offset: number) { weekAnchor.value = addDays(weekAnchor.value, offset * 7) }
function moveMonth(offset: number) { const date = parseDate(monthAnchor.value); date.setMonth(date.getMonth() + offset); monthAnchor.value = dateString(date) }
function showNotice(text: string, type: Notice['type'] = 'success') { notice.value = { text, type }; window.setTimeout(() => { notice.value = null }, 2800) }
function messageOf(error: unknown) { return String(error).replace(/^Error:\s*/, '') || '操作失败，请稍后重试' }

function todayString() { return dateString(new Date()) }
function dateString(date: Date) { return `${date.getFullYear()}-${String(date.getMonth() + 1).padStart(2, '0')}-${String(date.getDate()).padStart(2, '0')}` }
function parseDate(value: string) { return new Date(`${value}T12:00:00`) }
function addDays(value: string, amount: number) { const date = parseDate(value); date.setDate(date.getDate() + amount); return dateString(date) }
function weekDates(value: string) { const anchor = parseDate(value); const offset = (anchor.getDay() + 6) % 7; anchor.setDate(anchor.getDate() - offset); return Array.from({ length: 7 }, (_, index) => { const day = new Date(anchor); day.setDate(anchor.getDate() + index); return dateString(day) }) }
function calendarDays(value: string) { const anchor = parseDate(value); const year = anchor.getFullYear(); const month = anchor.getMonth(); const first = new Date(year, month, 1); const offset = (first.getDay() + 6) % 7; const daysInMonth = new Date(year, month + 1, 0).getDate(); const weekCount = Math.ceil((offset + daysInMonth) / 7); const start = new Date(year, month, 1 - offset); return Array.from({ length: weekCount * 7 }, (_, index) => { const day = new Date(start); day.setDate(start.getDate() + index); return { date: dateString(day), day: day.getDate(), inMonth: day.getMonth() === month } }) }
function holidayDescription(holiday: HolidayDay) { return `${holiday.name}：${holiday.isOffDay ? '休息日' : '调休工作日'}` }
function formatMonth(value: string) { const date = parseDate(value); return `${date.getFullYear()} 年 ${date.getMonth() + 1} 月` }
</script>
