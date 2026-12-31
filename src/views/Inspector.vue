<script setup lang="ts">
import { computed, ref, watch, nextTick } from 'vue'
import {
  ChevronLeft,
  ChevronRight,
  Copy,
  Columns2,
  Rows2,
  FileDiff,
  GitCommitHorizontal,
  GitBranchPlus,
  LoaderCircle,
  FileX2,
  FolderOpen,
  ChevronsUp,
  ChevronDown,
  TriangleAlert,
  CheckCheck,
  CheckCircle2,
  FileCode2,
  Plus,
  Minus,
} from '@lucide/vue'
import {
  desk,
  setDiffMode,
  current,
  currentFile,
  working,
  fileLayout,
  viewFile,
  copy,
  fileStep,
  stageFile,
  edits,
  reveal,
  choose,
  dialog,
  noBranch,
  loadWork,
} from '../lib/desk'
import { total, shortDate, oidShort, leaf } from '../lib/format'
import FileBadge from '../components/FileBadge.vue'
import DiffCode from '../components/DiffCode.vue'

const files = computed(() => fileLayout.value.files)
const totals = computed(() => total(files.value))
const c = computed(() => desk.revision)
const file = computed(() => currentFile.value)
const warnUnstage = ref(false)
watch([() => desk.file, () => desk.working?.stamp, () => desk.panel], () => {
  warnUnstage.value = false
})
function toggleStage() {
  const f = file.value
  if (!f) return
  if (f.stage && f.work && !warnUnstage.value) {
    warnUnstage.value = true
    return
  }
  warnUnstage.value = false
  stageFile(f, true)
}
const index = computed(() => files.value.findIndex((f) => f.path === desk.file))
const err = computed(
  () => desk.error.patch || desk.error.files || (working.value ? desk.error.work : desk.error.history),
)
const busy = computed(
  () =>
    desk.pending.files || (!c.value && desk.pending.history) || (!desk.working && desk.pending.work),
)
const split = computed(() => desk.split && !['A', 'D'].includes(file.value?.status || ''))
const title = computed(() => (working.value ? '工作区更改' : c.value?.subject))
const canvas = ref<HTMLElement>()
const anchor = ref<HTMLElement>()
const expand = ref(false)
const range = computed(() =>
  desk.stageView === 'staged'
    ? ['上次提交', '暂存区']
    : desk.stageView === 'unstaged'
      ? ['暂存区', '工作区']
      : ['上次提交', '工作区'],
)
const stats = computed(() => {
  const result = { plus: 0, minus: 0 }
  for (const line of desk.patch?.content?.split('\n').slice(3) ?? []) {
    if (line.startsWith('+') && !line.startsWith('+++ ')) result.plus++
    else if (line.startsWith('-') && !line.startsWith('--- ')) result.minus++
  }
  return working.value ? result : file.value
})
function reload() {
  if (desk.error.patch && desk.file) return viewFile(desk.file, true, desk.stageView)
  if (working.value) return loadWork()
  if (current.value) return choose(current.value, 'history')
}
watch(
  () => [desk.key, desk.revision?.oid, desk.tab],
  () => {
    expand.value = false
    canvas.value?.scrollTo(0, 0)
  },
)
watch(
  () => desk.file,
  async () => {
    await nextTick()
    if (canvas.value && anchor.value && canvas.value.scrollTop > anchor.value.offsetTop)
      anchor.value.scrollIntoView({ block: 'start' })
  },
)
</script>
<template>
  <div class="inspector scroll" ref="canvas">
    <div v-if="noBranch" class="empty hero-empty">
      <div class="empty-icon"><GitBranchPlus /></div>
      <h2>从一条任务分支开始</h2>
      <p>初始化空提交和独立工作树。已有文件会保留在原目录，远程不会改变。</p>
      <button class="primary" @click="dialog('init')">新建任务分支</button>
    </div>
    <div class="empty" v-else-if="err && !desk.error.patch">
      <TriangleAlert />
      <p>{{ err }}</p>
      <button class="secondary" @click="reload">重新读取</button>
    </div>
    <div v-else-if="busy && !c && !desk.file" class="skeleton">
      <div></div>
      <div></div>
      <div></div>
    </div>
    <div v-else-if="working && !files.length && !desk.pending.work" class="empty hero-empty">
      <div class="empty-icon"><TriangleAlert v-if="desk.working?.busy" /><CheckCircle2 v-else /></div>
      <h2>
        {{
          desk.working?.mergeHead
            ? '等待完成合并提交'
            : desk.working?.busy
              ? 'Git 操作尚未结束'
              : '工作树干净'
        }}
      </h2>
      <p class="break" :title="current?.tree?.path">
        {{
          desk.working?.mergeHead
            ? '没有文件差异，仍需提交才能完成这次合并。'
            : desk.working?.busy || leaf(current?.tree?.path || '')
        }}
      </p>
      <button class="secondary" @click="reveal(current)"><FolderOpen />打开目录</button>
    </div>
    <div v-else-if="!title && !desk.file" class="empty">
      <GitCommitHorizontal />从左侧选择一个提交或工作树
    </div>
    <div v-else class="inspection-content">
      <section class="summary">
        <h1 class="selectable break">{{ title }}</h1>
        <div v-if="c && !working" class="row commit-byline">
          <span class="author-avatar">{{ Array.from(c.author)[0]?.toUpperCase() }}</span><b
            class="selectable"
            >{{ c.author }}</b
          >
          <time>{{ shortDate(c.ts, true) }}</time>
          <button class="hash" title="复制完整提交哈希" @click="copy(c.oid, '已复制提交哈希')">
            <GitCommitHorizontal />{{ oidShort(c.oid) }}<Copy />
          </button>
          <span v-if="c.parents.length > 1" class="muted">与第一父提交对比</span>
        </div>
        <div v-if="working" class="row commit-byline">
          <button @click="reveal(current)" class="path-label truncate" :title="current?.tree?.path">
            <FolderOpen /><span class="truncate">{{ leaf(current?.tree?.path || '') }}</span>
          </button>
          <span v-if="edits.stage && file && !file.stage" class="muted truncate"
            >未暂存，不会随本次提交</span
          >
        </div>
        <p v-if="c?.body && !working" class="description selectable" :class="{ clamped: !expand }">
          {{ c.body.trim() }}
        </p>
        <button
          class="expand-btn"
          v-if="c?.body && (c.body.length > 160 || c.body.split('\n').length > 3)"
          @click="expand = !expand"
        >
          <ChevronsUp v-if="expand" /><ChevronDown v-else />{{ expand ? '收起' : '展开全文' }}
        </button>
      </section>
      <div class="diff-toolbar row">
        <b>{{ files.length }} 个文件</b>
        <template v-if="!working && files.length"
          ><span class="added">+{{ totals.plus }}</span
          ><span class="removed">−{{ totals.minus }}</span></template
        >
        <span class="spacer"></span>
        <div class="segments views">
          <button
            :class="{ on: desk.split }"
            title="修改文件时左右对照，单侧文件自动铺满"
            data-id="split"
            @click="setDiffMode(true)"
          >
            <Columns2 />左右对照
          </button>
          <button
            :class="{ on: !desk.split }"
            title="统一视图"
            data-id="inline"
            @click="setDiffMode(false)"
          >
            <Rows2 />统一视图
          </button>
        </div>
      </div>
      <div v-if="desk.pending.files" class="skeleton">
        <div></div>
        <div></div>
      </div>
      <template v-else-if="file">
        <article class="change-card" ref="anchor">
          <header class="diff-head row">
            <FileBadge :path="desk.file" />
            <button
              class="file-path"
              :title="desk.file + ' · 点击复制相对路径'"
              @click="copy(desk.file, '文件路径已复制')"
            >
              <span class="muted truncate" v-if="desk.file.includes('/')">{{
                desk.file.slice(0, desk.file.lastIndexOf('/') + 1)
              }}</span><b class="truncate">{{ leaf(desk.file) }}</b>
            </button>
            <template
              v-if="
                stats &&
                !desk.pending.patch &&
                !file.binary &&
                !desk.patch?.binary &&
                !desk.patch?.truncated
              "
            >
              <span class="added">+{{ stats.plus }}</span
              ><span class="removed">−{{ stats.minus }}</span>
            </template>
            <span class="spacer"></span>
            <button
              v-if="
                working &&
                !desk.working?.busy &&
                file.status !== 'U' &&
                !current?.tree?.locked &&
                !warnUnstage
              "
              class="text-btn quiet-btn stage-toggle"
              data-id="stage-file"
              :disabled="!!desk.busy || desk.refreshing || desk.pending.work"
              :title="file.stage ? '取消暂存此文件，保留工作区内容' : '将此文件的修改加入 Git 暂存区'"
              @click="toggleStage"
            >
              <Minus v-if="file.stage" /><Plus v-else />{{ file.stage ? '取消暂存' : '暂存' }}
            </button>
            <div class="pager" v-if="files.length > 1">
              <button
                class="icon-btn sm"
                title="上一个文件  Alt+↑"
                :disabled="index <= 0"
                @click="fileStep(-1)"
              >
                <ChevronLeft />
              </button>
              <span>{{ index + 1 }} / {{ files.length }}</span>
              <button
                class="icon-btn sm"
                title="下一个文件  Alt+↓"
                :disabled="index === files.length - 1"
                @click="fileStep(1)"
              >
                <ChevronRight />
              </button>
            </div>
          </header>
          <div class="notice caution stage-alert" v-if="warnUnstage">
            <TriangleAlert /><span
              >此文件还有未暂存的改动。取消暂存仅保留工作区版本，暂存区里的独立版本会被移除。</span
            >
            <button class="text-btn" @click="warnUnstage = false">返回</button>
            <button class="text-btn" data-id="confirm-unstage" @click="toggleStage">
              确认取消暂存
            </button>
          </div>
          <div class="stages row" v-if="working && file.stage && file.work">
            <button
              :class="{ chosen: desk.stageView === 'all' }"
              @click="viewFile(file.path, true, 'all')"
            >
              全部变化
            </button>
            <button
              :class="{ chosen: desk.stageView === 'staged' }"
              @click="viewFile(file.path, true, 'staged')"
            >
              <CheckCheck />已暂存
            </button>
            <button
              :class="{ chosen: desk.stageView === 'unstaged' }"
              @click="viewFile(file.path, true, 'unstaged')"
            >
              未暂存
            </button>
          </div>
          <div class="diff-captions" v-if="split && !file.binary && !desk.patch?.binary">
            <span
              >{{ working ? range[0] : c?.parents.length ? '父提交' : '空目录' }}
              <code v-if="!working && c?.parents.length">{{ oidShort(c.parents[0]) }}</code></span
            >
            <span
              >{{ working ? range[1] : '本次提交'
              }}<code v-if="!working && c">{{ oidShort(c.oid) }}</code></span
            >
          </div>
          <div v-if="desk.error.patch" class="empty compact-empty">
            <TriangleAlert />
            <p>{{ desk.error.patch }}</p>
            <button class="link-btn" @click="reload">重新读取</button>
          </div>
          <div v-else-if="desk.pending.patch" class="state-line diff-loader">
            <LoaderCircle class="spin" />读取差异
          </div>
          <div v-else-if="file.binary || desk.patch?.binary" class="state-line diff-loader">
            <FileX2 />二进制文件，无文本差异
          </div>
          <div v-else-if="desk.patch?.truncated" class="empty compact-empty">
            <FileCode2 /><b>文件过大，已跳过渲染</b>
            <p>请使用编辑器查看完整内容。</p>
          </div>
          <DiffCode v-else-if="desk.patch?.content" :content="desk.patch.content" :split="split" />
          <div class="state-line diff-loader" v-else><FileDiff />没有可显示的文本差异</div>
        </article>
        <button
          v-for="f in files.filter((f) => f.path !== desk.file).slice(0, 80)"
          :key="f.path"
          class="change-card closed-card diff-head row"
          @click="viewFile(f.path)"
        >
          <FileBadge :path="f.path" /><span class="truncate">{{ f.path }}</span
          ><span class="spacer"></span>
          <template v-if="!working && !f.binary"
            ><span class="added">+{{ f.plus }}</span
            ><span class="removed">−{{ f.minus }}</span></template
          >
          <span v-else class="file-status" :class="'is-' + f.status">{{ f.status }}</span><ChevronRight
            :size="15"
          />
        </button>
        <div v-if="files.length > 81" class="state-line">其余文件可从左侧文件列表选择</div>
      </template>
      <div v-else class="state-line diff-loader">此提交未改变文件内容</div>
    </div>
  </div>
</template>
