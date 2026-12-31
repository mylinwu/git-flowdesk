<script setup lang="ts">
import { computed, ref, watch, onMounted } from 'vue'
import { open } from '@tauri-apps/plugin-dialog'
import {
  Check,
  Cloud,
  FolderOpen,
  LoaderCircle,
  LogIn,
  Plus,
  RefreshCw,
  Settings2,
  ShieldCheck,
  Sparkles,
  Pencil,
  ChevronDown,
} from '@lucide/vue'
import {
  desk,
  repo,
  prefs,
  locals,
  dialog,
  remotes,
  fetchNow,
  checkAgents,
  write,
  notify,
  fail,
  refresh,
} from '../lib/desk'
import { theme } from '../lib/theme'
import { modes } from '../lib/merge'
import type { Agent, Config, Prefs } from '../lib/types'
import { rpc } from '../lib/api'
import { protectedName } from '../lib/format'
const clone = <T,>(v: T): T => JSON.parse(JSON.stringify(v))
const initialPrefs = ref(clone(prefs.value!))
const initialAgent = ref(clone(desk.boot!.store.agent))
const p = ref<Prefs>(clone(initialPrefs.value))
const conf = ref<Config>(clone(initialAgent.value))
const b = computed(() => desk.boot!)
const selected = computed(() => b.value.agents.find((a) => a.id === conf.value.provider)!)
const source = computed(() => selected.value.id)
const options = computed(() => locals.value.filter((e) => !protectedName(e.name) && e.name !== 'prod'))
const prefsDirty = computed(() => JSON.stringify(p.value) !== JSON.stringify(initialPrefs.value))
const agentDirty = computed(() => JSON.stringify(conf.value) !== JSON.stringify(initialAgent.value))
const dirty = computed(() => prefsDirty.value || agentDirty.value)
const saving = ref(false)
const tips = [
  {
    value: 'auto',
    label: '信任 AI，验证通过后继续',
    note: '批量处理所有支持的文本冲突，仅在意图不明或检查未通过时暂停。',
  },
  { value: 'low', label: '仅自动处理低风险冲突', note: '复杂结果集中确认，不需要逐个触发 AI。' },
  { value: 'review', label: '批量生成后统一确认', note: '先展示整批建议，确认后再写入合并结果。' },
]
function checkIfVisible() {
  if (
    desk.lastSettings === 'agent' &&
    !desk.cliChecking &&
    b.value.agents.some((a) => a.status === '已安装')
  )
    checkAgents()
}
onMounted(checkIfVisible)
watch(() => desk.lastSettings, checkIfVisible)
async function selectPath() {
  const path = await open({
    title: '选择本机 CLI 入口',
    multiple: false,
    filters: [{ name: 'CLI', extensions: ['exe', 'js'] }],
  })
  if (path) conf.value.binaries[source.value] = path
}
async function login() {
  try {
    await rpc('login', '', { provider: source.value })
    notify('已唤起 CLI 登录。完成后请重新检测状态。')
  } catch (e) {
    fail(e)
  }
}
async function save() {
  if (saving.value || desk.busy) return
  saving.value = true
  try {
    if (agentDirty.value) {
      const agents = await write<Agent[]>('保存 AI 配置', 'saveAgent', { config: conf.value })
      b.value.agents = agents
      b.value.store.agent = clone(conf.value)
      initialAgent.value = clone(conf.value)
      checkAgents()
    }
    if (prefsDirty.value) {
      await write('保存仓库偏好', 'savePrefs', { prefs: p.value })
      initialPrefs.value = clone(p.value)
      if (repo.value) repo.value.prefs = clone(p.value)
      await refresh(undefined, true)
    }
    notify('设置已保存', 'success')
  } catch (e) {
    fail(e)
  } finally {
    saving.value = false
  }
}
function revert() {
  p.value = clone(initialPrefs.value)
  conf.value = clone(initialAgent.value)
}
</script>
<template>
  <div class="preferences">
    <div class="scroll">
      <div class="form-page">
        <div class="row page-heading">
          <h1>设置</h1>
          <span class="spacer"></span><span class="muted">{{ desk.boot?.git }}</span>
        </div>
        <div class="segments settings-tabs">
          <button :class="{ on: desk.lastSettings === 'repo' }" @click="desk.lastSettings = 'repo'">
            <Settings2 />仓库
          </button>
          <button
            data-id="agent-settings"
            :class="{ on: desk.lastSettings === 'agent' }"
            @click="desk.lastSettings = 'agent'"
          >
            <Sparkles />AI 助手
          </button>
          <button
            data-id="remote-settings"
            :class="{ on: desk.lastSettings === 'remote' }"
            @click="desk.lastSettings = 'remote'"
          >
            <Cloud />远程
          </button>
        </div>
        <template v-if="desk.lastSettings === 'repo'">
          <div class="setting-row">
            <div><b>外观</b><small>对所有仓库即时生效</small></div>
            <select data-id="theme" v-model="theme" class="select">
              <option value="light">浅色</option>
              <option value="dark">深色</option>
              <option value="system">跟随系统</option>
            </select>
          </div>
          <h3 class="pref-title">工作流</h3>
          <p class="help break selectable">{{ repo?.root }}</p>
          <div class="setting-row" v-if="b.editors.length || p.editor">
            <div><b>工作树编辑器</b><small>按 Ctrl + E 在独立窗口中打开</small></div>
            <select class="select" v-model="p.editor" data-id="editor-select">
              <option value="">自动 · {{ b.editors[0] || '资源管理器' }}</option>
              <option v-if="p.editor && !b.editors.includes(p.editor)" :value="p.editor" disabled>
                {{ p.editor }} 未找到
              </option>
              <option v-for="app of b.editors" :key="app" :value="app">{{ app }}</option>
            </select>
          </div>
          <div class="setting-row">
            <div><b>默认提测分支</b><small>创建工作树时可以单独指定</small></div>
            <select class="select" v-model="p.target">
              <option value="">优先 test，其次 dev</option>
              <option v-for="e in options" :key="e.name">{{ e.name }}</option>
            </select>
          </div>
          <div class="setting-row">
            <div><b>默认合并方式</b><small>每次预检时都可以调整</small></div>
            <select class="select" v-model="p.mode">
              <option v-for="m in modes" :key="m.id" :value="m.id">{{ m.title }}</option>
            </select>
          </div>
          <div class="setting-row">
            <div><b>合入 prod 时</b><small>合到 prod 不会自动更新主干</small></div>
            <select class="select" v-model="p.prodMode">
              <option v-for="m in modes" :key="m.id" :value="m.id">{{ m.title }}</option>
            </select>
          </div>
          <div class="setting-row">
            <div><b>共享 node_modules</b><small>默认复用主工作树依赖，不自动安装</small></div>
            <button
              class="switch"
              role="switch"
              :aria-checked="p.share"
              @click="p.share = !p.share"
              aria-label="共享依赖"
            ></button>
          </div>
          <div class="setting-row">
            <div><b>回到窗口时自动刷新</b><small>仅检查本地状态，不主动连接远程</small></div>
            <button
              class="switch"
              role="switch"
              :aria-checked="p.refresh"
              @click="p.refresh = !p.refresh"
              aria-label="自动刷新"
            ></button>
          </div>
          <div class="notice">
            <ShieldCheck /><span
              >master 和 main 受保护。仅允许从已跟踪的同名上游快进拉取。所有推送均禁止强推。</span
            >
          </div>
        </template>
        <template v-else-if="desk.lastSettings === 'agent'">
          <div class="setting-row">
            <div>
              <b>此仓库使用 AI</b
              ><small>{{
                p.aiDisabled
                  ? '已关闭提交说明生成与 AI 冲突处理，仍可手写提交、比较和无冲突合并。'
                  : '仅在生成提交说明或执行有冲突的合并时提供相关代码。'
              }}</small>
            </div>
            <button
              class="switch"
              role="switch"
              aria-label="此仓库使用 AI"
              data-id="allow-ai"
              :aria-checked="!p.aiDisabled"
              @click="p.aiDisabled = !p.aiDisabled"
            ></button>
          </div>
          <div class="row pref-title">
            <h3>本机 AI CLI</h3>
            <div class="spacer"></div>
            <button class="text-btn" :disabled="desk.cliChecking" @click="checkAgents()">
              <RefreshCw :class="{ spin: desk.cliChecking }" />{{
                desk.cliChecking ? '检测中' : '重新检测'
              }}
            </button>
          </div>
          <div class="agent-grid">
            <button
              v-for="a in b.agents"
              :key="a.id"
              :class="{ active: source === a.id }"
              @click="conf.provider = a.id"
            >
              <div class="row">
                <b>{{ a.name }}</b>
                <div class="spacer"></div>
                <Check v-if="source === a.id" />
              </div>
              <small
                ><i
                  class="ping"
                  :class="{ ok: a.status === '已登录', amber: a.detected && a.status !== '已登录' }"
                ></i
                >{{ a.status }} · {{ conf.models[a.id] || a.model }}</small
              >
            </button>
          </div>
          <label class="field"
            >模型 <small>留空使用经济档默认值</small
            ><input
              class="input"
              data-id="model"
              v-model.trim="conf.models[source]"
              :placeholder="selected.model"
              :key="source"
              spellcheck="false"
          /></label>
          <details class="cli-path">
            <summary class="row">
              <ChevronDown />指定 CLI 路径<span class="muted truncate" :title="selected.path">{{
                selected.path || '自动识别'
              }}</span>
            </summary>
            <div class="row">
              <input
                class="input"
                v-model.trim="conf.binaries[source]"
                placeholder="留空自动识别 exe 或 JS 入口"
              /><button class="secondary" @click="selectPath"><FolderOpen />选择</button>
            </div>
          </details>
          <div class="row login-row">
            <span class="muted">CLI 与模型在所有仓库共用</span><span class="spacer"></span
            ><button class="secondary" :disabled="!selected.detected || agentDirty" @click="login">
              <LogIn />{{ selected.status === '已登录' ? '重新登录' : '登录' }} {{ selected.name }}
            </button>
          </div>
          <div class="notice">
            <ShieldCheck /><span
              >复用 CLI
              登录，不保存密钥。选中的代码差异、冲突片段和必要上下文可能传送至模型服务，请确认符合团队规定。</span
            >
          </div>
          <h3 class="pref-title">当前仓库的冲突处理策略</h3>
          <label class="radio-item" v-for="tip in tips" :key="tip.value">
            <input
              type="radio"
              :disabled="p.aiDisabled"
              v-model="p.agentMode"
              :value="tip.value"
            /><span
              ><b>{{ tip.label }}</b
              ><small>{{ tip.note }}</small></span
            >
          </label>
          <h3 class="pref-title">提交说明提示词</h3>
          <p v-pre class="help">
            支持 {{ task }}、{{ branch }}。应用自动附上所选差异，首行使用 Conventional Commits。
          </p>
          <textarea
            class="input prompt"
            :disabled="p.aiDisabled"
            v-model="p.prompt"
            data-id="prompt"
            rows="5"
            maxlength="2500"
          ></textarea>
        </template>
        <template v-else>
          <div class="row pref-title">
            <h3>远程仓库</h3>
            <div class="spacer"></div>
            <button class="secondary" @click="dialog('remote')"><Plus />添加远程</button>
          </div>
          <div class="remote-item" v-for="r in remotes" :key="r">
            <div class="row">
              <Cloud /><b>{{ r }}</b
              ><span class="spacer"></span
              ><button class="text-btn" @click="dialog('remote', undefined, r)"><Pencil />编辑</button
              ><button class="text-btn" :disabled="!!desk.busy" @click="fetchNow(r)">
                <RefreshCw />Fetch
              </button>
            </div>
            <p class="selectable break">{{ desk.snap?.remotes[r] }}</p>
          </div>
          <p class="help" v-if="!remotes.length">添加地址后即可获取远程分支和推送任务。</p>
          <div class="notice">
            <ShieldCheck /><span
              >Fetch 仅更新远程引用。Pull 和 Push 以当前选中分支的上游为准，无上游时优先使用 origin
              下的同名分支。</span
            >
          </div>
          <p class="help">
            GitHub CLI
            {{
              desk.boot?.gh
                ? '已识别，发起 PR 时会检查访问权限。'
                : '未找到，发起 GitHub PR 前需要安装并登录 gh。'
            }}
          </p>
        </template>
      </div>
    </div>
    <footer class="action-bar" v-if="dirty">
      <span class="muted">有未保存的设置</span>
      <div class="spacer"></div>
      <button class="secondary" @click="revert">还原</button
      ><button class="primary" data-id="save-settings" :disabled="saving || !!desk.busy" @click="save">
        <LoaderCircle v-if="saving" class="spin" />保存设置
      </button>
    </footer>
  </div>
</template>
