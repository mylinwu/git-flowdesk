export interface Prefs {
  editor: string
  target: string
  mode: Mode
  prodMode: Mode
  agentMode: 'auto' | 'low' | 'review'
  aiDisabled?: boolean
  share: boolean
  prompt: string
  refresh: boolean
}
export type Mode = 'local' | 'push' | 'pr'
export interface WorkInfo {
  title: string
  branch: string
  base: string
  baseOid: string
  back: string
  target: string
  shared: string
  created: string
  path: string
}
export interface Log {
  time: string
  action: string
  detail: string
  ok: boolean
  from: string
  to: string
  link: string
}
export interface Repo {
  id: string
  name: string
  root: string
  common: string
  prefs: Prefs
  works: WorkInfo[]
  records: Log[]
  lastFetch: string
}
export interface Branch {
  name: string
  reference: string
  oid: string
  remote: boolean
  upstream: string
  ahead: number
  behind: number
  gone: boolean
  subject: string
  ts: number
}
export interface Tree {
  path: string
  branch: string
  oid: string
  main: boolean
  locked: boolean
  missing: boolean
  problem: string
  count: number
  unmerged: boolean
  operation?: string
  info?: WorkInfo
  behindMaster: number
  inferredBase: string
  integrated: boolean
  tested: boolean
  localTest: boolean
  sharingWarning?: string
}
export interface Snapshot {
  repo: Repo
  branches: Branch[]
  trees: Tree[]
  remotes: Record<string, string>
  defaultRef: string
  primaryRef: string
  orphanJobs: string[]
  stashCount?: number
  automaticStashes?: number
}
export interface Config {
  provider: string
  models: Record<string, string>
  binaries: Record<string, string>
}
export interface Agent {
  id: string
  name: string
  model: string
  path: string
  detected: boolean
  status: string
}
export interface Store {
  current: string
  repos: Repo[]
  agent: Config
}
export interface Boot {
  version: string
  platform: string
  arch: string
  startupPath: string
  startupError: string
  editors: string[]
  notice: string
  store: Store
  git: string
  agents: Agent[]
  gh: boolean
}
export interface Entry {
  key: string
  name: string
  ref: string
  oid: string
  branch?: Branch
  tree?: Tree
  type: 'tree' | 'local' | 'remote'
}
export interface Revision {
  oid: string
  parents: string[]
  subject: string
  body: string
  author: string
  ts: number
}
export interface Change {
  path: string
  status: string
  stage: string
  work: string
  plus: number
  minus: number
  binary: boolean
  sensitive: boolean
}
export interface Work {
  mergeHead: string
  files: Change[]
  branch: string
  oid: string
  busy: string
  stamp: string
}
export interface Patch {
  content: string
  binary: boolean
  truncated: boolean
}
export interface Site {
  path: string
  branch: string
  stamp: string
}
export interface StashPreview {
  site: Site
  count: number
  staged: number
  untracked: number
  sensitive: number
}
export interface StashEntry {
  oid: string
  slot: number
  branch: string
  note: string
  created: number
  automatic: boolean
}
export interface StashPart {
  name: string
  before: string
  after: string
  files: Change[]
  count: number
}
export interface Restore {
  site: Site
  oid: string
  remove: boolean
}
export interface Sync {
  shelf?: StashPreview
  branch: string
  dest: string
  remote: string
  head: string
  tip: string
  direction: 'push' | 'pull'
  ahead: number
  behind: number
  commits: Revision[]
  blocked: string
  address: string
}
export interface Check {
  path: string
  branch: string
  head: string
  shared: string
  blocks: string[]
  preserved: string
}
export interface MergeRequest {
  untrackedRemote?: string
  sources: string[]
  target: string
  mode: Mode
}
export interface Source {
  reference: string
  name: string
  oid: string
  count: number
  commits: Revision[]
  conflicts: string[]
  pending: boolean
}
export interface Comparison {
  before: string
  after: string
  fileCount: number
  files: Change[]
  ahead: number
  behind: number
}
export interface Plan {
  shelf?: StashPreview
  request: MergeRequest
  sources: Source[]
  targetOid: string
  remote: string
  dest: string
  remoteOid: string
  url: string
  warnings: string[]
  blocked: string[]
  previewOid: string
  fileCount: number
  files: Change[]
  stamp: string
  github: string
}
export interface Resolution {
  id: string
  code: string
  why: string
  unsure: boolean
}
export interface Answer {
  layer?: string
  conflict: {
    id: string
    path: string
    base: string
    source: string
    target: string
    context: string
    after: string
    low: boolean
  }
  result: Resolution
}
export interface Outcome {
  restore?: Restore
  needsRecovery?: boolean
  backupOid?: string
  state: 'complete' | 'review' | 'partial'
  message: string
  head: string
  link: string
  answers: Answer[]
  bridge: string
}
export interface Step {
  job: string
  phase: string
  message: string
  percent: number
  time: string
}
export type Panel = 'trees' | 'inspect' | 'compare' | 'merge' | 'records' | 'settings' | 'stashes'
export type Dialog =
  | 'repos'
  | 'new'
  | 'carry'
  | 'tree'
  | 'clean'
  | 'track'
  | 'sync'
  | 'remote'
  | 'init'
  | 'recover'
  | 'exit'
  | 'help'
  | ''
export type Intent = 'request' | 'merge' | 'into' | 'back' | 'test' | 'base'
export type JobState =
  'idle' | 'draft' | 'planning' | 'ready' | 'running' | 'review' | 'partial' | 'complete' | 'error'
