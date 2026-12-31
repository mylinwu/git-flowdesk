<script setup lang="ts">
import { ref, computed, reactive, nextTick, watch } from 'vue'
import {
  Search,
  Plus,
  ChevronRight,
  Network,
  GitBranch,
  LockKeyhole,
  Cloud,
  Ellipsis,
  PanelTop,
  PanelsTopLeft,
  Settings2,
  History,
  X,
  SlidersHorizontal,
  FolderGit2,
  GitMerge,
} from '@lucide/vue'
import {
  desk,
  choose,
  dialog,
  panel,
  settings,
  locals,
  foreign,
  trees,
  remotes,
  repo,
  noBranch,
} from '../lib/desk'
import { startMerge } from '../lib/merge'
import { local, pretty, protectedName, stateOf } from '../lib/format'
import type { Entry } from '../lib/types'

const input = ref<HTMLInputElement>()
const scrolling = ref<HTMLElement>()
const folded = reactive(new Set<string>())
const dragging = ref<Entry>()
const over = ref('')
const focus = () => {
  input.value?.focus()
  input.value?.select()
}
defineExpose({ focus })
const q = computed(() => desk.query.trim().toLowerCase())
function rank(e: Entry) {
  const order = [desk.snap?.defaultRef, 'test', 'dev', 'prod']
  const i = order.indexOf(e.name)
  return i === -1 ? 20 : i
}
function search(list: Entry[]) {
  if (!q.value) return list
  return list.filter((e) =>
    [e.name, e.tree?.info?.title, e.tree?.info?.base, e.tree?.path].some((n) =>
      n?.toLowerCase().includes(q.value),
    ),
  )
}
const collator = new Intl.Collator('zh-CN', { numeric: true })
function byName(a: Entry, b: Entry) {
  return collator.compare(a.name, b.name)
}
// 排序只随仓库快照更新，连续输入搜索词时直接筛选。
const ordered = computed(() => {
  const list = [...trees.value].sort(
    (a, b) =>
      Number(!!a.tree?.main) - Number(!!b.tree?.main) ||
      Number(!!b.tree?.info?.back) - Number(!!a.tree?.info?.back) ||
      byName(a, b),
  )
  return [
    { id: 'trees', label: '工作树', rows: list },
    {
      id: 'local',
      label: '本地分支',
      rows: [...locals.value].sort((a, b) => rank(a) - rank(b) || byName(a, b)),
    },
    ...remotes.value.map((r) => ({
      id: 'remote:' + r,
      label: '远程 · ' + r,
      rows: foreign.value.filter((e) => e.name.startsWith(r + '/')).sort(byName),
    })),
    ...(remotes.value.length ? [] : [{ id: 'none', label: '远程分支', rows: [] as Entry[] }]),
  ]
})
const sections = computed(() =>
  !q.value
    ? ordered.value
    : ordered.value
        .map((group) => ({ ...group, rows: search(group.rows) }))
        .filter((group) => group.rows.length),
)
function closed(id: string) {
  return !q.value && (id.startsWith('remote:') ? !folded.has(id) : folded.has(id) || id === 'none')
}
function flip(id: string) {
  if (id === 'none') settings('remote')
  else if (folded.has(id)) folded.delete(id)
  else folded.add(id)
}
function caption(e: Entry) {
  const t = e.tree!
  if (t.problem) return t.problem
  if (t.missing) return '目录不可用'
  if (t.main) return '主工作树'
  if (t.info?.base) return '基于 ' + pretty(t.info.base)
  if (t.inferredBase) return '创建自 ' + pretty(t.inferredBase)
  if (t.info?.back) return '合回 ' + t.info.back
  return t.info?.title || (!t.branch ? '游离 HEAD' : t.info ? '直接开发' : '来源待关联')
}
function displayName(e: Entry) {
  return e.type === 'remote' ? e.name.slice(e.name.indexOf('/') + 1) : e.name
}
function tooltip(e: Entry) {
  return [
    e.name,
    e.tree?.info?.title,
    e.tree?.path,
    e.branch?.upstream ? '上游 ' + e.branch.upstream : '',
    e.branch?.subject,
    e.tree?.behindMaster
      ? '落后 ' + pretty(desk.snap?.primaryRef || '') + ' ' + e.tree.behindMaster + ' 个提交'
      : '',
  ]
    .filter(Boolean)
    .join('\n')
}
function show(e: Entry, ev: MouseEvent) {
  const rect = (ev.currentTarget as HTMLElement).getBoundingClientRect()
  desk.context = {
    entry: e,
    x: ev.type === 'contextmenu' ? ev.clientX : rect.right - 8,
    y: ev.type === 'contextmenu' ? ev.clientY : rect.bottom,
  }
}
function drag(e: Entry, ev: DragEvent) {
  if (!e.ref || !ev.dataTransfer) {
    ev.preventDefault()
    return
  }
  dragging.value = e
  ev.dataTransfer.setData('text/plain', e.name)
  ev.dataTransfer.effectAllowed = 'copy'
}
function dragEnd() {
  dragging.value = undefined
  over.value = ''
}
function canDrop(e: Entry) {
  return (
    !!dragging.value &&
    e.type !== 'remote' &&
    !!e.ref &&
    dragging.value.ref !== local(e.name) &&
    !protectedName(e.name)
  )
}
function onDragOver(e: Entry, ev: DragEvent) {
  if (!canDrop(e) || !ev.dataTransfer) return
  ev.preventDefault()
  ev.dataTransfer.dropEffect = 'copy'
  over.value = e.key
}
function drop(e: Entry) {
  if (canDrop(e)) startMerge(dragging.value, 'merge', e.name)
  dragging.value = undefined
  over.value = ''
}
function top() {
  const item = sections.value.flatMap((g) => g.rows)[0]
  if (item) choose(item)
}
function navigate(ev: KeyboardEvent) {
  if (!['ArrowDown', 'ArrowUp', 'Home', 'End'].includes(ev.key)) return
  const rows = Array.from(scrolling.value!.querySelectorAll<HTMLButtonElement>('button.ref-link'))
  const index = rows.indexOf(ev.target as HTMLButtonElement)
  if (index < 0) return
  ev.preventDefault()
  rows[
    ev.key === 'Home' ? 0 : ev.key === 'End' ? rows.length - 1 : index + (ev.key === 'ArrowUp' ? -1 : 1)
  ]?.focus()
}
watch(
  () => desk.key,
  async () => {
    const e = foreign.value.find((e) => e.key === desk.key)
    if (e) folded.add('remote:' + e.name.split('/')[0])
    await nextTick()
    scrolling.value?.querySelector('.ref-row.selected')?.scrollIntoView({ block: 'nearest' })
  },
  { immediate: true },
)
</script>
<template>
  <div class="nav-head">
    <div class="row">
      <h2>源代码管理</h2>
      <div class="spacer"></div>
      <button class="icon-btn" title="打开仓库  Ctrl+O" @click="dialog('repos')"><FolderGit2 /></button>
      <button
        class="icon-btn"
        data-id="new-tree"
        title="新建工作树  Ctrl+N"
        :disabled="!!desk.busy"
        @click="dialog(noBranch ? 'init' : 'new')"
      >
        <Plus :size="18" />
      </button>
    </div>
    <label class="search"
      ><Search /><input
        ref="input"
        v-model="desk.query"
        data-id="search"
        autocomplete="off"
        placeholder="搜索分支、工作树"
        @keydown.enter="top"
      /><button v-if="desk.query" class="icon-btn sm" @click="desk.query = ''"><X /></button
      ><kbd v-else>Ctrl K</kbd></label
    >
  </div>
  <div class="rail-body scroll" ref="scrolling" @keydown="navigate">
    <section v-for="g in sections" :key="g.id" class="ref-group">
      <div class="row group-head">
        <button class="toggle-group" :aria-expanded="!closed(g.id)" @click="flip(g.id)">
          <ChevronRight :class="{ rotate: !closed(g.id) }" /><span class="truncate">{{ g.label }}</span
          ><span class="muted">{{ g.rows.length }}</span>
        </button>
        <button
          v-if="g.id === 'trees'"
          class="tree-overview"
          :class="{ chosen: desk.panel === 'trees' }"
          title="工作树总览  Ctrl+Alt+W"
          data-id="all-trees"
          @click="panel('trees')"
        >
          <PanelsTopLeft />总览
        </button>
        <button
          v-if="g.id.startsWith('remote') || g.id === 'none'"
          title="配置远程地址"
          class="icon-btn sm"
          @click="settings('remote')"
        >
          <SlidersHorizontal />
        </button>
      </div>
      <div v-if="!closed(g.id)" role="group" :aria-label="g.label">
        <div
          v-for="e in g.rows"
          :key="e.key"
          class="ref-row"
          :data-ref="e.ref"
          :data-type="e.type"
          :class="{
            selected: desk.key === e.key,
            tree: e.type === 'tree',
            drop: over === e.key,
            dragging: dragging?.key === e.key,
            'menu-open': desk.context?.entry.key === e.key,
          }"
          @contextmenu.prevent.stop="show(e, $event)"
          :draggable="!!e.ref"
          @dragstart="drag(e, $event)"
          @dragover="onDragOver(e, $event)"
          @dragleave="over = ''"
          @drop.prevent="drop(e)"
          @dragend="dragEnd"
        >
          <button
            class="ref-link"
            :title="tooltip(e)"
            :aria-current="desk.key === e.key"
            @click="choose(e)"
            @dblclick="e.tree && choose(e, 'work')"
            @keydown.shift.f10.prevent="show(e, $event as unknown as MouseEvent)"
          >
            <Network v-if="e.type === 'tree' && !e.tree?.main" /><PanelTop
              v-else-if="e.type === 'tree'"
            /><Cloud v-else-if="e.type === 'remote'" /><GitBranch v-else />
            <span class="ref-content">
              <span class="ref-main"
                ><b class="truncate">{{ displayName(e) }}</b>
                <span
                  v-if="e.type === 'tree' && e.tree && stateOf(e.tree)[0]"
                  class="ref-badge"
                  :class="[stateOf(e.tree)[1], { count: /^\d+$/.test(stateOf(e.tree)[0]) }]"
                  >{{ stateOf(e.tree)[0] }}</span
                >
                <LockKeyhole v-else-if="protectedName(e.name)" class="ref-end" />
                <small v-else-if="e.branch?.gone" class="warn">上游丢失</small>
                <span v-else-if="e.branch?.ahead || e.branch?.behind" class="tracking"
                  ><span v-if="e.branch.ahead" class="ok">↑{{ e.branch.ahead }}</span
                  ><span class="warn" v-if="e.branch.behind">↓{{ e.branch.behind }}</span></span
                >
                <Network v-else-if="e.tree && e.type === 'local'" class="ref-end" />
              </span>
              <span v-if="e.type === 'tree'" class="ref-caption truncate">{{ caption(e) }}</span>
            </span>
          </button>
          <button class="quick-merge" v-if="e.ref" title="新建合并请求" @click="startMerge(e)">
            <GitMerge />
          </button>
          <button class="menu-trigger ref-more" title="更多操作" @click.stop="show(e, $event)">
            <Ellipsis />
          </button>
        </div>
        <p v-if="!g.rows.length" class="quiet">
          {{ g.id === 'local' ? '暂无本地分支' : 'Fetch 后显示远程分支' }}
        </p>
      </div>
    </section>
    <div v-if="!sections.length" class="empty compact-empty">
      <Search />没有找到匹配项<button class="link-btn" @click="desk.query = ''">清空搜索</button>
    </div>
  </div>
  <div class="rail-foot" v-if="repo">
    <button
      class="text-btn"
      data-id="records"
      :class="{ chosen: desk.panel === 'records' }"
      @click="panel('records')"
    >
      <History />操作记录
    </button>
    <button
      class="text-btn"
      data-id="settings"
      :class="{ chosen: desk.panel === 'settings' }"
      @click="settings()"
    >
      <Settings2 />仓库设置
    </button>
  </div>
</template>
