<script setup lang="ts">
import { computed, ref, watch, nextTick } from 'vue'
import {
  GitBranch,
  Network,
  Cloud,
  Ellipsis,
  History,
  GitCompare,
  Info,
  FileDiff,
  SquareCode,
  LoaderCircle,
  GitMerge,
  CheckCircle2,
  FolderOpen,
  TriangleAlert,
  ChevronDown,
  ArrowUpRight,
  ArrowRight,
  Search,
  GitBranchPlus,
  Trash2,
  Sparkles,
} from '@lucide/vue'
import {
  desk,
  branchLabel,
  current,
  choose,
  dialog,
  hasChanges,
  working,
  loadMore,
  revision,
  reveal,
  openEditor,
  editor,
  visibleChanges,
  stageFiles,
  toggleStage,
  edits,
  prefs,
  noBranch,
  loadWork,
  pendingMerge,
  unresolved,
  finishing,
} from '../lib/desk'
import { pendingResolution } from '../lib/merge'
import { nextAction, next } from '../lib/tasks'
import { oidShort, shortDate, protectedName } from '../lib/format'
import Composer from '../components/Composer.vue'
import ChangeList from '../components/ChangeList.vue'
import { compareBranches } from '../lib/comparison'
const tree = computed(() => current.value?.tree)
const search = ref(false),
  query = ref('')
const list = ref<HTMLElement>()
const filter = ref<HTMLInputElement>()
const rows = computed(() =>
  desk.commits.filter((c) =>
    [c.author, c.subject, c.oid, c.body].some((s) =>
      s.toLowerCase().includes(query.value.toLowerCase()),
    ),
  ),
)
const err = computed(() => (working.value ? desk.error.work : desk.error.history || desk.error.files))
function menu(e: MouseEvent) {
  const rect = (e.currentTarget as HTMLElement).getBoundingClientRect()
  if (current.value) desk.context = { entry: current.value, x: rect.left, y: rect.bottom }
}
watch(
  () => desk.nav,
  () => {
    search.value = false
    query.value = ''
  },
)
watch(
  () => desk.revision?.oid,
  async () => {
    await nextTick()
    list.value?.querySelector('.commit-entry.current')?.scrollIntoView({ block: 'nearest' })
  },
)
function toggleFilter() {
  search.value = !search.value
  query.value = ''
  if (search.value) nextTick(() => filter.value?.focus())
}
</script>
<template>
  <div v-if="current" class="activity-head">
    <div class="row activity-name">
      <Network v-if="current.type === 'tree'" /><Cloud
        v-else-if="current.type === 'remote'"
      /><GitBranch v-else />
      <h2 class="truncate" :title="current.name">{{ current.name }}</h2>
      <button
        class="icon-btn sm open-editor"
        v-if="editor && tree && !tree.missing"
        :title="'在 ' + editor + ' 中打开工作树  Ctrl+E'"
        @click="openEditor(current)"
      >
        <SquareCode />
      </button>
      <button
        class="icon-btn sm"
        v-if="tree && !tree.missing"
        title="在资源管理器中打开"
        @click="reveal(current)"
      >
        <FolderOpen />
      </button>
      <button class="icon-btn sm menu-trigger" data-id="current-menu" title="更多操作" @click="menu">
        <Ellipsis />
      </button>
    </div>
    <button v-if="tree" class="branch-label truncate" :title="tree.path" @click="dialog('tree')">
      {{ branchLabel(current) }}<ArrowUpRight :size="12" />
    </button>
    <span v-else class="branch-label truncate">{{ branchLabel(current) }}</span>
    <div class="segments activities">
      <button :class="{ on: !working }" data-id="history" @click="choose(current, 'history')">
        <History />提交记录
      </button>
      <button
        :class="{ on: working }"
        data-id="work"
        :title="!tree ? '先为此分支新建工作树' : undefined"
        :disabled="current.type === 'remote' || !!tree?.missing"
        @click="tree ? choose(current, 'work') : dialog('new', current, 'existing')"
      >
        <FileDiff />更改<span v-if="tree" class="counter" :class="{ filled: hasChanges }">{{
          hasChanges
        }}</span>
      </button>
    </div>
  </div>
  <div v-if="noBranch" class="empty compact-empty">
    <GitBranchPlus /><b>仓库还没有提交</b>
    <p>初始化独立任务分支后，可以在新的工作树里开始开发。</p>
    <button class="secondary" @click="dialog('init')">开始第一个任务</button>
  </div>
  <div v-else-if="err" class="empty">
    <TriangleAlert />
    <p>{{ err }}</p>
    <button v-if="current" class="secondary" @click="choose(current, desk.tab)">重新读取</button>
  </div>
  <template v-else-if="!working">
    <div class="timeline" :class="{ small: desk.files.length || desk.pending.files }">
      <div class="list-heading row">
        <template v-if="!search"
          >最近提交
          <span class="muted">{{ desk.commits.length }}{{ desk.more ? '+' : '' }}</span></template
        >
        <input
          v-else
          ref="filter"
          class="input compact-input"
          placeholder="筛选已载入的提交、作者、哈希"
          v-model="query"
          @keydown.esc="toggleFilter"
        />
        <div class="spacer"></div>
        <button
          v-if="!search && current?.ref"
          class="icon-btn sm"
          data-id="activity-compare"
          title="比较分支  Ctrl+Shift+D"
          @click="compareBranches()"
        >
          <GitCompare />
        </button>
        <button class="icon-btn sm" title="筛选提交" @click="toggleFilter"><Search /></button>
      </div>
      <div class="commit-list scroll" ref="list" :key="desk.key">
        <button
          v-for="c in rows"
          :key="c.oid"
          class="commit-entry"
          :class="{ current: c.oid === desk.revision?.oid }"
          :title="c.subject + '\n' + c.author + ' · ' + shortDate(c.ts, true) + '\n' + c.oid"
          @click="revision(c, '', true)"
        >
          <span class="timeline-point" :class="{ joined: c.parents.length > 1 }"></span>
          <span class="commit-summary truncate">{{ c.subject }}</span>
          <span class="row meta"
            ><span class="truncate">{{ c.author }}</span
            ><span>{{ shortDate(c.ts) }}</span
            ><span class="spacer"></span><code>{{ oidShort(c.oid) }}</code></span
          >
        </button>
        <div v-if="desk.pending.history" class="state-line">
          <LoaderCircle class="spin" />正在读取提交
        </div>
        <div v-else-if="!rows.length" class="state-line">没有匹配的提交</div>
        <button class="more" v-if="desk.more && !desk.pending.history" @click="loadMore">
          加载更多<ChevronDown />
        </button>
      </div>
    </div>
    <div class="file-section" v-if="desk.files.length || desk.pending.files">
      <div class="state-line" v-if="desk.pending.files"><LoaderCircle class="spin" />读取文件</div>
      <ChangeList v-else />
    </div>
  </template>
  <template v-else>
    <div v-if="desk.pending.work && !desk.working" class="state-line">
      <LoaderCircle class="spin" />正在检查工作树
    </div>
    <template v-else-if="visibleChanges.length || finishing">
      <div class="file-section working-section" :key="desk.key">
        <div v-if="pendingMerge" class="merge-hint">
          <b class="row"
            ><GitMerge />{{
              unresolved ? '发现 ' + unresolved + ' 个冲突文件' : '已准备好完成原合并'
            }}</b
          >
          <p>
            {{
              unresolved
                ? '仅接手未被手动编辑的冲突。检查通过后暂存，保留其他更改。'
                : '合并提交将包含整个暂存区。'
            }}
          </p>
          <button
            v-if="unresolved && !protectedName(current?.name || '') && !prefs?.aiDisabled"
            class="secondary full"
            data-id="resolve-pending"
            :disabled="!!desk.busy"
            @click="pendingResolution"
          >
            <Sparkles />AI 批量解决并暂存
          </button>
          <p v-else-if="unresolved">
            {{
              prefs?.aiDisabled
                ? '此仓库已关闭 AI，请在原目录解决冲突。'
                : '主干受保护，请在原目录处理。'
            }}
          </p>
        </div>
        <div v-if="stageFiles.length && !pendingMerge" class="row picker-line">
          <select
            :value="edits.stage ? 'stage' : 'all'"
            :disabled="!!desk.busy"
            class="select"
            @change="toggleStage(($event.target as HTMLSelectElement).value === 'stage')"
          >
            <option value="all">选择文件提交</option>
            <option value="stage">仅提交暂存区 · {{ stageFiles.length }}</option>
          </select>
        </div>
        <ChangeList />
      </div>
      <Composer v-if="!unresolved || !pendingMerge" />
    </template>
    <div v-else-if="desk.working?.busy" class="empty compact-empty">
      <Info />
      <p>{{ desk.working.busy }}</p>
      <button class="link-btn" @click="loadWork()">重新检查</button>
    </div>
    <div v-else class="empty compact-empty">
      <CheckCircle2 /><b>工作树干净</b>
      <p>没有待提交的更改</p>
      <button class="link-btn" @click="loadWork()">重新检查</button>
    </div>
  </template>
  <div
    v-if="nextAction && (!working || (!visibleChanges.length && !finishing && !desk.working?.busy))"
    class="activity-foot"
  >
    <button class="secondary full" data-id="next" :disabled="!!desk.busy" @click="next">
      <FileDiff v-if="nextAction.action === 'changes'" />
      <FolderOpen v-else-if="nextAction.action === 'open'" /><Trash2
        v-else-if="nextAction.action === 'clean'"
      /><GitBranchPlus v-else-if="['track', 'new'].includes(nextAction.action)" /><GitMerge
        v-else
      /><span class="truncate">{{ nextAction.label }}</span
      ><ArrowRight class="arrow" :size="14" />
    </button>
  </div>
</template>
