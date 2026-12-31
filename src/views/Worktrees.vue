<script setup lang="ts">
import { ref, computed } from 'vue'
import {
  Network,
  PanelTop,
  Plus,
  Ellipsis,
  ArrowRight,
  FolderOpen,
  SquareCode,
  Link2,
  LockKeyhole,
  GitBranch,
  RefreshCw,
  GitCompare,
  Check,
} from '@lucide/vue'
import {
  desk,
  dialog,
  choose,
  reveal,
  refresh,
  remotes,
  noBranch,
  editor,
  openEditor,
} from '../lib/desk'
import { taskList, proceed } from '../lib/tasks'
import { pretty, protectedName, shortDate } from '../lib/format'
import { compareBranches } from '../lib/comparison'
import { milestones } from '../lib/taskPolicy'
import type { Entry } from '../lib/types'
const filter = ref('all')
const groups = [
  { id: 'all', label: '全部' },
  { id: 'attention', label: '需处理' },
  { id: 'working', label: '进行中' },
  { id: 'ok', label: '已合入' },
]
const count = (id: string) => taskList.value.filter((t) => id === 'all' || t.tone === id).length
const tasks = computed(() =>
  taskList.value
    .filter((t) => filter.value === 'all' || t.tone === filter.value)
    .map((t) => ({ ...t, steps: milestones(t, !!remotes.value.length) })),
)
function source(e: Entry) {
  const tree = e.tree!
  if (tree.info?.base) return '基于 ' + pretty(tree.info.base)
  if (tree.inferredBase) return '创建自 ' + pretty(tree.inferredBase)
  if (tree.info) return '直接开发'
  return '设置来源与去向'
}
function show(e: Entry, event: MouseEvent) {
  const r = (event.currentTarget as HTMLElement).getBoundingClientRect()
  desk.context = {
    entry: e,
    x: event.type === 'contextmenu' ? event.clientX : r.right,
    y: event.type === 'contextmenu' ? event.clientY : r.bottom,
  }
}
</script>
<template>
  <div class="scroll tasks-board">
    <div class="form-page">
      <div class="row page-heading">
        <h1>工作树</h1>
        <div class="spacer"></div>
        <button
          class="icon-btn"
          aria-label="刷新工作树"
          title="刷新工作树"
          :disabled="!!desk.busy || desk.refreshing"
          @click="refresh()"
        >
          <RefreshCw :class="{ spin: desk.refreshing }" />
        </button>
        <button
          class="primary compact"
          :disabled="!!desk.busy"
          @click="dialog(noBranch ? 'init' : 'new')"
        >
          <Plus />新建工作树
        </button>
      </div>
      <div class="task-filters row">
        <template v-for="g in groups" :key="g.id">
          <button
            v-if="count(g.id) || filter === g.id"
            :class="{ on: filter === g.id }"
            @click="filter = g.id"
          >
            {{ g.label }} <span>{{ count(g.id) }}</span>
          </button>
        </template>
      </div>
      <div class="task-list">
        <article
          v-for="t in tasks"
          :key="t.entry.key"
          class="task-entry"
          :data-task="t.entry.name"
          @contextmenu.prevent="show(t.entry, $event)"
        >
          <div class="row task-top">
            <button
              class="task-title"
              :title="t.entry.name + ' · ' + t.entry.tree?.path"
              @click="choose(t.entry)"
            >
              <PanelTop v-if="t.entry.tree?.main" /><Network v-else />
              <b class="truncate">{{ t.entry.tree?.info?.title || t.entry.name }}</b>
            </button>
            <LockKeyhole v-if="protectedName(t.entry.name)" :size="14" class="muted" />
            <span class="task-tone truncate" :class="t.tone" :title="t.status">{{ t.status }}</span>
            <span class="spacer"></span>
            <button
              v-if="editor"
              class="icon-btn sm"
              :title="'在 ' + editor + ' 中打开工作树'"
              :disabled="t.entry.tree?.missing"
              @click="openEditor(t.entry)"
            >
              <SquareCode />
            </button>
            <button
              class="icon-btn sm"
              title="打开工作目录"
              :disabled="t.entry.tree?.missing"
              @click="reveal(t.entry)"
            >
              <FolderOpen />
            </button>
            <button class="icon-btn sm menu-trigger" title="工作树操作" @click="show(t.entry, $event)">
              <Ellipsis />
            </button>
          </div>
          <div v-if="t.entry.tree" class="task-route row">
            <button
              class="truncate"
              :title="t.entry.tree.path + ' · 修改来源与去向'"
              @click="dialog('tree', t.entry)"
            >
              <template v-if="t.entry.tree.info?.title">
                <GitBranch /><span class="truncate name">{{ t.entry.name }}</span
                ><span class="dot">·</span>
              </template>
              <span class="truncate">{{ t.entry.tree.main ? '主工作树' : source(t.entry) }}</span>
            </button>
            <button
              class="shared"
              v-if="t.entry.tree.info?.shared"
              title="管理与主工作树共享的 node_modules"
              @click="dialog('tree', t.entry)"
            >
              <Link2 />共享依赖
            </button>
          </div>
          <ol v-if="t.steps.length" class="stages-road" aria-label="任务进度">
            <li
              v-for="step in t.steps"
              :key="step.label"
              :class="step.phase"
              :aria-current="step.phase === 'next' ? 'step' : undefined"
              :title="[step.label, step.branch].join(' ')"
            >
              <span class="point"><Check v-if="step.phase === 'done'" /></span>
              <span>{{ step.label }}</span>
              <span
                v-if="step.branch && ['合回', '提测'].includes(step.label)"
                class="truncate destination"
                >{{ step.branch }}</span
              >
            </li>
          </ol>
          <button
            v-if="t.entry.tree?.sharingWarning"
            class="text-btn warn"
            @click="dialog('tree', t.entry)"
          >
            依赖共享需检查<ArrowRight />
          </button>
          <div class="row task-foot">
            <time v-if="t.entry.branch?.ts" class="truncate" :title="t.entry.branch.subject"
              >{{ shortDate(t.entry.branch.ts) }} 最近提交</time
            >
            <span class="spacer"></span>
            <button
              v-if="t.entry.ref && t.entry.oid"
              class="text-btn compare-task"
              @click="compareBranches(t.entry)"
            >
              <GitCompare />比较
            </button>
            <button
              class="secondary"
              :class="{ 'accent-btn': t.tone === 'working' || t.tone === 'attention' }"
              :title="t.label"
              :disabled="!!desk.busy && !['changes', 'open', 'edit', 'inspect'].includes(t.action)"
              @click="proceed(t)"
            >
              <span class="truncate">{{ t.label }}</span><ArrowRight />
            </button>
          </div>
        </article>
        <div v-if="!tasks.length" class="empty compact-empty">当前分类下没有工作树</div>
      </div>
    </div>
  </div>
</template>
<style scoped>
.tasks-board {
  scrollbar-gutter: stable;
}
.tasks-board .form-page {
  max-width: 920px;
}
.task-filters {
  margin: 19px 0 14px;
  gap: 6px;
  flex-wrap: wrap;
}
.task-filters button {
  font-size: 12.5px;
  padding: 5px 10px;
  color: var(--muted);
  border-radius: 7px;
  gap: 7px;
}
.task-filters button span {
  font-size: 11.5px;
}
.task-filters button.on,
.task-filters button:hover {
  color: var(--text);
  background: var(--control);
}
.task-filters button.on {
  font-weight: 570;
}
.task-list {
  display: grid;
  gap: 12px;
}
.task-entry {
  padding: 15px 17px 13px;
  border: 1px solid var(--line);
  border-radius: 14px;
  min-width: 0;
  transition: border-color 0.16s;
}
.task-entry:hover {
  border-color: var(--border);
  box-shadow: 0 3px 12px #15152006;
}
.task-top {
  gap: 6px;
}
.task-top .icon-btn {
  color: var(--muted);
}
.task-title {
  font-size: 14px;
  min-width: 0;
  gap: 9px;
  justify-content: flex-start;
}
.task-title b {
  font-weight: 610;
}
.task-title svg {
  color: var(--muted);
}
.task-title:hover,
.task-route button:hover {
  color: var(--accent);
}
.task-route {
  font-size: 12px;
  gap: 9px;
  color: var(--muted);
  margin: 4px 0 0 26px;
}
.task-route button {
  overflow: hidden;
  gap: 6px;
  justify-content: flex-start;
}
.task-route .name {
  color: var(--label);
}
.task-route svg {
  height: 13px;
  width: 13px;
}
.task-route .dot {
  color: var(--faint);
}
.task-route .shared {
  white-space: nowrap;
  flex: none;
  gap: 5px;
  padding-left: 9px;
  border-left: 1px solid var(--border);
}
.task-tone {
  flex-shrink: 0;
  max-width: 38%;
  font-size: 11px;
  border-radius: 6px;
  padding: 2px 7px;
  line-height: 1.65;
  margin-left: 4px;
  color: var(--muted);
  background: var(--control);
}
.task-tone.working {
  color: var(--accent);
  background: var(--lavender);
}
.task-tone.attention {
  color: var(--warning);
  background: var(--orange-bg);
}
.task-tone.ok {
  color: var(--ok);
  background: var(--good-bg);
}
.stages-road {
  display: flex;
  align-items: center;
  gap: 8px;
  list-style: none;
  margin: 16px 0 2px;
  padding: 11px 13px;
  background: var(--subtle);
  border-radius: 9px;
}
.stages-road li {
  display: flex;
  align-items: center;
  white-space: nowrap;
  min-width: 0;
  gap: 5px;
  font-size: 11.5px;
  color: var(--muted);
}
.stages-road li:has(.destination) {
  flex-shrink: 1;
}
.stages-road li:not(:has(.destination)) {
  flex-shrink: 0;
}
.stages-road li + li:before {
  content: '';
  height: 1px;
  flex: none;
  width: clamp(9px, 3cqw, 30px);
  background: var(--border);
  margin-right: 3px;
}
.point {
  display: grid;
  place-content: center;
  height: 10px;
  width: 10px;
  border-radius: 50%;
  border: 1.5px solid var(--border);
  flex: none;
}
.done .point {
  background: var(--ok);
  border-color: var(--ok);
}
.done .point svg {
  color: white;
  width: 8px;
  height: 8px;
  stroke-width: 3;
}
.stages-road li.done {
  color: var(--label);
}
.stages-road li.next {
  font-weight: 590;
  color: var(--accent);
}
.next .point {
  border: 2.5px solid var(--accent);
  box-shadow: 0 0 0 3px var(--lavender);
}
.task-foot {
  padding-top: 12px;
  gap: 6px;
}
.task-foot time {
  font-size: 11.5px;
  color: var(--muted);
}
.task-foot button {
  font-size: 12px;
  height: 31px;
}
.task-foot .secondary {
  min-width: 96px;
  max-width: 65%;
  padding: 0 10px;
}
.task-foot .accent-btn {
  color: var(--accent);
  background: var(--lavender);
  border-color: transparent;
}
.task-foot .accent-btn:hover {
  background: var(--active);
}
@container inspector (max-width:600px) {
  .task-entry {
    padding: 12px;
  }
  .task-route {
    margin-left: 0;
  }
  .task-filters {
    gap: 2px;
  }
  .task-filters button {
    padding: 4px 7px;
  }
  .stages-road {
    gap: 6px;
    padding: 9px;
  }
  .stages-road li {
    gap: 4px;
    font-size: 11px;
  }
  .stages-road li + li:before {
    width: 9px;
    margin-right: 1px;
  }
  .task-foot time {
    display: none;
  }
  .task-top .icon-btn:first-of-type {
    display: none;
  }
}
@container inspector (max-width:490px) {
  .destination {
    display: none;
  }
  .stages-road {
    justify-content: space-between;
  }
}
</style>
