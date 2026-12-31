<script setup lang="ts">
import {
  FolderOpen,
  FolderGit2,
  ChevronRight,
  LoaderCircle,
  TriangleAlert,
  RefreshCw,
  FlaskConical,
} from '@lucide/vue'
import { desk, boot, browse, switchTo, sample } from '../lib/desk'
import { computed } from 'vue'
const creating = computed(() => desk.busy === '创建练习仓库')
</script>
<template>
  <div class="welcome scroll">
    <div v-if="!desk.ready || desk.opening || creating" class="empty">
      <img src="../logo.svg" alt="FlowDesk" width="54" />
      <div class="row">
        <LoaderCircle class="spin" />{{
          creating
            ? '正在准备本地练习仓库'
            : desk.opening
              ? '正在读取工作树和分支'
              : '正在启动 FlowDesk'
        }}
      </div>
    </div>
    <div v-else class="welcome-card">
      <div class="welcome-graph" aria-hidden="true">
        <svg
          viewBox="0 0 400 96"
          fill="none"
          stroke="currentColor"
          stroke-width="1.6"
          stroke-linecap="round"
        >
          <path
            d="M0 48H400 M20 20H96C128 20 120 48 152 48 M46 76H112C144 76 136 48 168 48 M230 48H264C298 48 292 20 322 20H398 M244 48C274 48 274 76 305 76H380"
          />
          <g fill="var(--canvas)">
            <circle
              v-for="(pt, i) in [
                [44, 48],
                [95, 20],
                [107, 48],
                [86, 76],
                [278, 48],
                [325, 20],
                [352, 48],
                [308, 76],
              ]"
              :key="i"
              :cx="pt[0]"
              :cy="pt[1]"
              r="4"
            />
          </g>
        </svg>
        <img src="../logo.svg" alt="" width="58" height="58" />
      </div>
      <h1>打开一个仓库</h1>
      <p>在工作树之间推进任务，合并时无需切换分支。</p>
      <div v-if="desk.boot?.notice" class="notice warn">
        <TriangleAlert /><span>{{ desk.boot.notice }}</span>
      </div>
      <div v-if="desk.err" class="notice error">
        <TriangleAlert /><span>{{ desk.err }}</span
        ><button class="icon-btn" title="重试" @click="boot()"><RefreshCw /></button>
      </div>
      <div class="welcome-actions row">
        <button class="primary" @click="browse" data-id="browse">
          <FolderOpen />选择本地仓库 <kbd>Ctrl O</kbd>
        </button>
        <button
          class="secondary"
          :disabled="!desk.boot?.git"
          @click="sample"
          data-id="sample"
          title="创建包含真实提交、分支与冲突的本地练习仓库"
        >
          <FlaskConical />试用示例仓库
        </button>
      </div>
      <div class="recent-welcome" v-if="desk.boot?.store.repos.length">
        <h3>最近打开</h3>
        <button
          v-for="r in desk.boot.store.repos.slice(0, 4)"
          :key="r.id"
          @click="switchTo(r.id)"
          class="row"
        >
          <FolderGit2 /><b>{{ r.name }}</b
          ><span class="truncate">{{ r.root }}</span
          ><span class="spacer"></span><ChevronRight />
        </button>
      </div>
      <p v-else class="help">请选择你信任的仓库。示例仓库及其 Git 远程都在本机。</p>
    </div>
  </div>
</template>
