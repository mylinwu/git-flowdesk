<script lang="ts">
// 同一工作树切换到别处再回来时保留折叠状态。路径只在内存中短暂保存。
const foldMemory = new Map<string, Set<string>>()
function rememberFolders(key: string, value: Set<string>) {
  foldMemory.delete(key)
  foldMemory.set(key, value)
  if (foldMemory.size > 32) foldMemory.delete(foldMemory.keys().next().value!)
}
function knownFolders(key: string) {
  return new Set(foldMemory.get(key))
}
</script>
<script setup lang="ts">
import { computed, ref, shallowRef, watch } from 'vue'
import { useFileViewport } from '../lib/fileViewport'
import {
  CheckCheck,
  TriangleAlert,
  ShieldAlert,
  Plus,
  Minus,
  ListTree,
  List,
  ChevronsDownUp,
  ChevronsUpDown,
  Folder,
  FolderOpen,
  ChevronRight,
  ChevronDown,
} from '@lucide/vue'
import {
  expandedRows,
  selectionIndex,
  type FileLayout,
  type FolderRow,
  type TreeRow,
} from '../lib/fileTree'
import {
  desk,
  edits,
  selected,
  toggleFiles,
  viewFile,
  fileLayout,
  setFileTree,
  current as activeEntry,
  stageFile,
  working,
} from '../lib/desk'
import { leaf, total } from '../lib/format'
import FileBadge from './FileBadge.vue'

const props = defineProps<{
  comparison?: FileLayout
  currentPath?: string
  scope?: string
  conflicts?: ReadonlySet<string>
  filter?: string
}>()
const emit = defineEmits<{ open: [path: string] }>()
const layout = computed(() => props.comparison || fileLayout.value)
const checkboxes = computed(() => !props.comparison && working.value)
const locked = computed(() => edits.value.stage || !!desk.busy)
const canStage = computed(
  () =>
    checkboxes.value &&
    !activeEntry.value?.tree?.locked &&
    !!activeEntry.value?.tree?.branch &&
    !desk.working?.busy &&
    !desk.working?.mergeHead,
)
const current = computed(() => (props.comparison ? props.currentPath : desk.file))
const index = computed(() => selectionIndex(layout.value.files, checkboxes.value ? selected.value : []))
const totals = computed(() => total(layout.value.files))
const statuses: Record<string, string> = { A: '新增', M: '修改', D: '删除', U: '冲突', T: '类型更改' }
const scope = computed(
  () =>
    props.scope ||
    [desk.id, desk.key, desk.tab, working.value ? edits.value.stage : desk.revision?.oid].join('|'),
)
const folded = shallowRef(new Set<string>())
const list = ref<HTMLElement>()
const rows = computed(() => expandedRows(layout.value, folded.value))
const { windowed, window: viewport, reveal, rowHeight } = useFileViewport(list, rows)
const anyOpen = computed(() => rows.value.some((d) => d.kind === 'folder' && !folded.value.has(d.path)))
const classes = (row: TreeRow) =>
  row.kind === 'file'
    ? { 'file-row': true, selected: current.value === row.path }
    : {
        'dir-row': true,
        folded: folded.value.has(row.path),
        'active-parent': current.value?.startsWith(row.path + '/'),
      }
function remember(value: Set<string>) {
  folded.value = value
  if (!props.filter) rememberFolders(scope.value, value)
}
function fold(path: string) {
  const value = new Set(folded.value)
  if (!value.delete(path)) value.add(path)
  remember(value)
}
function foldAll() {
  remember(anyOpen.value ? new Set(layout.value.folders.map((f) => f.path)) : new Set())
  list.value?.scrollTo({ top: 0 })
}
function browse(row: TreeRow) {
  if (row.kind === 'folder') fold(row.path)
  else if (props.comparison) emit('open', row.path)
  else viewFile(row.path)
}
function check(row?: TreeRow) {
  if (locked.value || !checkboxes.value) return
  if (!row || row.kind === 'folder') {
    toggleFiles(index.value.toggle(row))
  } else {
    const paths = new Set(index.value.chosen)
    if (!paths.delete(row.path)) paths.add(row.path)
    toggleFiles([...paths])
  }
}
function hint(row?: FolderRow) {
  if (edits.value.stage) return '仅提交暂存区，保留现有暂存范围'
  const { clear, skipped } = index.value.range(row)
  return (
    (clear ? '取消选择' : '选择') +
    (row ? '目录 ' + row.path : '全部文件') +
    (skipped ? ' · 批量选取跳过 ' + skipped + ' 个敏感、冲突或部分暂存文件' : '')
  )
}
function navigate(event: KeyboardEvent) {
  if (event.altKey || event.shiftKey || event.ctrlKey || event.metaKey || event.isComposing) return
  const from = (event.target as HTMLElement).closest<HTMLElement>('[data-row]')
  if (!from) return
  const i = Number(from.dataset.row)
  const row = rows.value[i]
  if (!row) return
  const isDir = row.kind === 'folder'
  let next = i
  switch (event.key) {
    case 'Home':
      next = 0
      break
    case 'End':
      next = rows.value.length - 1
      break
    case 'ArrowUp':
      next--
      break
    case 'ArrowDown':
      next++
      break
    case 'ArrowLeft':
      if (isDir && !folded.value.has(row.path)) fold(row.path)
      else if (row.parent)
        next = rows.value.findIndex((r) => r.kind === 'folder' && r.path === row.parent)
      break
    case 'ArrowRight':
      if (!isDir) return
      if (folded.value.has(row.path)) fold(row.path)
      else next++
      break
    case ' ':
      if (!checkboxes.value || locked.value) return
      check(row)
      break
    default:
      return
  }
  event.preventDefault()
  if (i !== next) void reveal(next, true)
}
function revealCurrent() {
  const path = current.value
  if (!path) return
  if (layout.value.tree && folded.value.size) {
    const value = new Set(folded.value)
    for (const dir of value) if (path.startsWith(dir + '/')) value.delete(dir)
    if (value.size !== folded.value.size) remember(value)
  }
  void reveal(rows.value.findIndex((r) => r.kind === 'file' && r.path === path))
}
watch(
  [scope, () => props.filter],
  () => {
    folded.value = props.filter ? new Set() : knownFolders(scope.value)
  },
  { immediate: true },
)
watch(
  [
    scope,
    current,
    () => layout.value.tree,
    () => props.filter,
    () => (props.comparison ? 0 : desk.revealId),
  ],
  revealCurrent,
  { flush: 'post', immediate: true },
)
</script>
<template>
  <div class="files-head row" :class="{ 'compare-files-head': comparison }">
    <slot name="heading">
      <label v-if="checkboxes" class="row" :title="hint()">
        <input
          type="checkbox"
          data-id="all-files"
          :checked="index.range().checked"
          :indeterminate="index.range().partial"
          :disabled="locked || index.range().disabled"
          @change="check()"
        />
        {{ edits.stage ? '已暂存' : '全选' }}
        <span>{{ selected.length }} / {{ layout.files.length }}</span>
      </label>
      <template v-else
        >改动文件<span class="muted">{{ layout.files.length }}</span></template
      >
    </slot>
    <span class="spacer"></span>
    <template v-if="!checkboxes && !comparison">
      <span class="added">+{{ totals.plus }}</span
      ><span class="removed">−{{ totals.minus }}</span>
    </template>
    <button
      v-if="layout.tree && layout.folders.length"
      class="icon-btn sm collapse-folders"
      data-id="fold-files"
      :title="anyOpen ? '全部折叠' : '全部展开'"
      :aria-label="anyOpen ? '全部折叠' : '全部展开'"
      @click="foldAll"
    >
      <ChevronsDownUp v-if="anyOpen" /><ChevronsUpDown v-else />
    </button>
    <div class="file-modes row" role="group" aria-label="文件展示方式">
      <button
        class="icon-btn sm"
        title="树形视图"
        aria-label="树形视图"
        data-id="tree-view"
        :aria-pressed="layout.tree"
        @click="setFileTree(true)"
      >
        <ListTree />
      </button>
      <button
        class="icon-btn sm"
        title="列表视图"
        aria-label="列表视图"
        data-id="list-view"
        :aria-pressed="!layout.tree"
        @click="setFileTree(false)"
      >
        <List />
      </button>
    </div>
  </div>
  <div
    class="file-list scroll"
    :class="{ hierarchy: layout.tree, 'compare-files': comparison, windowed }"
    :style="{ '--row-height': rowHeight + 'px' }"
    ref="list"
    :key="scope"
    @keydown="navigate"
    :role="layout.tree ? 'tree' : 'list'"
    aria-label="改动文件"
  >
    <div
      v-if="viewport.top"
      role="presentation"
      aria-hidden="true"
      :style="{ height: viewport.top + 'px' }"
    ></div>
    <div
      v-for="(r, i) in viewport.rows"
      :key="r.kind + ':' + r.path"
      :class="classes(r)"
      :data-file="r.kind === 'file' ? r.path : undefined"
      :data-folder="r.kind === 'folder' ? r.path : undefined"
      :role="layout.tree ? 'treeitem' : 'listitem'"
      :aria-level="layout.tree ? r.depth + 1 : undefined"
      :aria-expanded="r.kind === 'folder' ? !folded.has(r.path) : undefined"
      :aria-current="r.kind === 'file' ? current === r.path : undefined"
      :style="{ '--depth': Math.min(5, r.depth) }"
      :title="
        r.kind === 'folder' ? r.path : r.path + ' · ' + (statuses[r.file.status] || r.file.status)
      "
    >
      <template v-if="r.kind === 'folder'">
        <input
          v-if="checkboxes"
          type="checkbox"
          :aria-label="'选择目录 ' + r.path"
          :title="hint(r)"
          :checked="index.range(r).checked"
          :indeterminate="index.range(r).partial"
          :disabled="locked || index.range(r).disabled"
          @change="check(r)"
        />
        <button
          class="row node"
          :data-row="i + viewport.start"
          :aria-expanded="!folded.has(r.path)"
          @click="browse(r)"
        >
          <ChevronRight v-if="folded.has(r.path)" /><ChevronDown v-else />
          <Folder v-if="folded.has(r.path)" class="folder" /><FolderOpen v-else class="folder" />
          <b class="truncate">{{ r.label }}</b><span class="spacer"></span>
          <span class="dir-count" :title="r.end - r.start + ' 个文件'"
            >{{ checkboxes && index.range(r).partial ? index.range(r).count + ' / ' : ''
            }}{{ r.end - r.start }}</span
          >
        </button>
      </template>
      <template v-else>
        <input
          type="checkbox"
          v-if="checkboxes"
          :aria-label="'选择 ' + r.path"
          :checked="index.chosen.has(r.path)"
          :disabled="locked"
          @change="check(r)"
        />
        <button class="row node" :data-row="i + viewport.start" :aria-label="r.path" @click="browse(r)">
          <FileBadge :path="r.path" />
          <span class="file-label"
            ><b class="truncate">{{ leaf(r.path) }}</b>
            <small class="truncate" v-if="!layout.tree && r.path.includes('/')">{{
              r.path.slice(0, r.path.lastIndexOf('/'))
            }}</small>
          </span>
          <span class="spacer"></span>
          <template v-if="comparison">
            <span v-if="conflicts?.has(r.path)" class="warn">冲突</span>
            <span v-if="r.file.binary" class="muted">二进制</span>
            <template v-else
              ><span class="added">+{{ r.file.plus }}</span
              ><span class="removed">−{{ r.file.minus }}</span></template
            >
          </template>
          <template v-else-if="checkboxes">
            <span v-if="r.file.sensitive" class="warn" title="可能包含凭据，不自动选中且不会交给 AI"
              ><ShieldAlert :size="13"
            /></span>
            <span v-if="r.file.stage && r.file.work" class="warn" title="部分暂存"
              ><TriangleAlert :size="13"
            /></span>
            <CheckCheck v-else-if="r.file.stage" class="muted" :size="13" title="已暂存" />
          </template>
          <span class="file-status" :class="'is-' + r.file.status">{{
            edits.stage && checkboxes && r.file.stage ? r.file.stage : r.file.status
          }}</span>
        </button>
        <button
          v-if="
            canStage && !(r.file.stage && r.file.work) && r.file.status !== 'U' && !r.file.sensitive
          "
          class="stage-quick"
          :aria-label="(r.file.stage ? '取消暂存 ' : '暂存 ') + r.path"
          data-id="quick-stage"
          :title="r.file.stage ? '取消暂存，保留本地改动' : '暂存此文件'"
          :disabled="!!desk.busy || desk.refreshing || desk.pending.work"
          @click="stageFile(r.file)"
        >
          <Minus v-if="r.file.stage" /><Plus v-else />
        </button>
      </template>
    </div>
    <div
      v-if="viewport.bottom"
      role="presentation"
      aria-hidden="true"
      :style="{ height: viewport.bottom + 'px' }"
    ></div>
    <div class="state-line" v-if="comparison && !rows.length">没有符合条件的文件</div>
  </div>
</template>
<style scoped>
.files-head {
  gap: 4px;
  padding-right: 4px;
  min-width: 0;
  white-space: nowrap;
  container-type: inline-size;
}
.files-head label {
  gap: 8px;
}
.file-modes {
  gap: 1px;
  background: var(--control);
  padding: 2px;
  border-radius: 8px;
}
.file-modes .icon-btn {
  width: 25px;
  height: 22px;
  border-radius: 6px;
  color: var(--muted);
}
.file-modes .icon-btn[aria-pressed='true'] {
  background: var(--canvas);
  color: var(--text);
  box-shadow:
    0 1px 3px #0001,
    0 0 0 1px #00000008;
}
.files-head .collapse-folders {
  color: var(--muted);
}
@container (max-width:245px) {
  .files-head .added,
  .files-head .removed {
    display: none;
  }
  .files-head label {
    gap: 5px;
    font-size: 11.5px;
  }
}
.file-list {
  min-height: 0;
}
.file-row {
  position: relative;
}
.file-row .stage-quick {
  position: absolute;
  right: 3px;
  top: 50%;
  transform: translateY(-50%);
  min-height: 23px;
  height: 23px;
  width: 23px;
  padding: 0;
  display: flex;
  justify-content: center;
  color: var(--label);
  border: 1px solid var(--line);
  background: var(--canvas);
  opacity: 0;
  pointer-events: none;
}
.file-row .stage-quick svg {
  width: 14px;
  height: 14px;
}
.file-row:hover .stage-quick,
.file-row .stage-quick:focus-visible {
  opacity: 1;
  pointer-events: auto;
}
.file-row .stage-quick:hover {
  border-color: var(--border);
  color: var(--accent);
  background: var(--lavender);
}
.file-list.windowed {
  overflow-anchor: none;
}
.file-list.windowed :is(.file-row, .dir-row),
.file-list.windowed :is(.file-row, .dir-row) .node {
  height: var(--row-height);
  margin-bottom: 0;
  min-height: 0;
}
.hierarchy .file-row,
.hierarchy .file-row button,
.dir-row,
.dir-row .node {
  min-height: 31px;
}
.dir-row {
  display: flex;
  gap: 9px;
  align-items: center;
  padding: 0 9px;
  border-radius: 7px;
  margin-bottom: 1px;
}
.dir-row:hover {
  background: var(--rail);
}
.dir-row.folded.active-parent {
  color: var(--accent);
  background: var(--lavender);
}
.node {
  min-width: 0;
}
.hierarchy .node {
  padding-inline-start: calc(16px * var(--depth));
}
.dir-row .node {
  flex: 1;
  text-align: left;
  justify-content: flex-start;
  gap: 4px;
  font-size: 12.4px;
}
.dir-row .node b {
  font-weight: 550;
}
.dir-row .node svg {
  height: 13px;
  width: 13px;
  color: var(--muted);
}
.dir-row .node svg.folder {
  height: 15px;
  width: 15px;
  margin-right: 3px;
  color: var(--label);
  stroke-width: 1.5;
}
.dir-count {
  color: var(--muted);
  font-weight: 450;
  font-size: 11px;
  white-space: nowrap;
  font-variant-numeric: tabular-nums;
}
.hierarchy .file-row .node {
  gap: 7px;
  padding-inline-start: calc(16px * var(--depth) + 1px);
}
.file-list input:enabled {
  cursor: pointer;
}
.file-list .file-row .warn {
  display: inline-flex;
  flex: none;
}
.compare-files-head {
  height: 34px;
  margin: 0 0 3px;
  padding-left: 3px;
}
.compare-files {
  max-height: clamp(92px, 19vh, 192px);
}
.compare-files .file-row.selected {
  background: var(--lavender);
  color: var(--accent);
}
.compare-files .file-row .node {
  min-height: 30px;
  line-height: 1.5;
  white-space: nowrap;
}
.compare-files .file-row {
  min-height: 30px;
}
.compare-files .added,
.compare-files .removed,
.compare-files .warn,
.compare-files .muted {
  font-size: 11.5px;
}
</style>
