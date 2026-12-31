<script setup lang="ts">
import { computed, ref } from 'vue'
import {
  Check,
  TriangleAlert,
  ExternalLink,
  History,
  ArrowRight,
  Search,
  Copy,
  GitBranchPlus,
  GitCompare,
} from '@lucide/vue'
import { desk, repo, launch, copy, dialog } from '../lib/desk'
import { oidShort } from '../lib/format'
import { compareRecord } from '../lib/comparison'
const q = ref('')
const list = computed(
  () =>
    repo.value?.records.filter((r) =>
      (r.action + ' ' + r.detail + ' ' + r.time).toLowerCase().includes(q.value.toLowerCase()),
    ) || [],
)
</script>
<template>
  <div class="scroll">
    <div class="form-page">
      <h1>操作记录</h1>
      <p class="lead">仅显示 FlowDesk 在这个仓库中记录的最近 160 次操作。</p>
      <div v-for="orphan in desk.snap?.orphanJobs" :key="orphan" class="notice caution">
        <TriangleAlert /><span class="selectable break"
          >检测到隔离工作树，请确认没有进行中的任务后再检查目录。<br />{{ orphan }}</span
        ><button class="icon-btn" @click="copy(orphan)"><Copy /></button>
      </div>
      <label class="search"><Search /><input v-model="q" placeholder="筛选操作、分支或时间" /></label>
      <div v-if="!list.length" class="empty compact-empty">
        <History />{{ q ? '没有匹配的操作' : '这里将显示提交、同步、合并和工作树操作' }}
      </div>
      <div v-for="(item, i) in list" :key="i" class="history-item">
        <div class="row">
          <Check v-if="item.ok" class="ok" /><TriangleAlert v-else class="warn" /><b>{{
            item.action
          }}</b>
          <div class="spacer"></div>
          <time>{{ item.time }}</time>
        </div>
        <p class="selectable break">{{ item.detail }}</p>
        <div class="row" v-if="item.to || item.link">
          <button v-if="item.from" class="hash" @click="copy(item.from)">
            {{ oidShort(item.from) }}
          </button>
          <ArrowRight v-if="item.from" />
          <button v-if="item.to" class="hash" @click="copy(item.to)">{{ oidShort(item.to) }}</button>
          <span class="spacer"></span>
          <button
            v-if="item.from && item.to && item.from !== item.to"
            class="link-btn"
            data-id="compare-record"
            @click="compareRecord(item)"
          >
            <GitCompare />查看差异
          </button>
          <button
            v-if="
              item.from &&
              item.to &&
              item.from !== item.to &&
              ['本地合并', '合并并推送', '本地提交', 'Pull'].includes(item.action)
            "
            class="link-btn"
            :disabled="!!desk.busy"
            @click="dialog('recover', undefined, item.from + '..' + item.to)"
          >
            <GitBranchPlus />保留操作前版本
          </button>
          <button v-if="item.link" class="link-btn" @click="launch(item.link)">
            打开 PR <ExternalLink />
          </button>
        </div>
      </div>
    </div>
  </div>
</template>
