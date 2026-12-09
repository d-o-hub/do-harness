// Type declarations for do-harness-sdk (JavaScript implementation in lib/sdk.mjs).

export const SDK_VERSION: string;
/** Envelope contract revision this SDK parses; couples to the CLI release. */
export const SCHEMA_VERSION: number;
/**
 * Default cap on captured output, in bytes, applied to stdout and to stderr
 * separately. Larger than Node's 1 MiB `spawnSync` default so ordinary
 * verification reports and task exports fit.
 */
export const DEFAULT_MAX_BUFFER: number;

export class HarnessError extends Error {
  exitCode: number | null;
  stderr: string;
  result: unknown;
  argv: string[] | null;
  /** Byte limit that was exceeded; set on `OutputLimitError`, null elsewhere. */
  limit: number | null;
  constructor(message: string, options?: HarnessErrorOptions);
}

export interface HarnessErrorOptions {
  exitCode?: number | null;
  stderr?: string;
  result?: unknown;
  argv?: string[] | null;
  limit?: number | null;
}

export class BinaryNotFoundError extends HarnessError {}
export class ParseError extends HarnessError {}
export class CliError extends HarnessError {}
/** The child exceeded `maxBuffer` and was killed: any captured output is a fragment. */
export class OutputLimitError extends HarnessError {}
export class VerifyFailed extends CliError {}
export class StatusNotGreen extends CliError {}

export interface SensorResult {
  name: string;
  ok: boolean;
  exitCode: number | null;
  durationMs: number | null;
  severity: string;
  allowFailure: boolean;
  warned: boolean;
  execution: string;
  reason: string | null;
  outputBytes: number | null;
  outputTruncated: boolean;
}

export interface VerifyResult {
  ok: boolean;
  root: string;
  failed: string[];
  unrunnable: string[];
  sensors: SensorResult[];
  /**
   * True when the CLI ran zero sensors, e.g. a changed-file selection that
   * matched nothing. `ok` then means "nothing failed", not "the checks passed";
   * absent in ordinary runs and reported as false here.
   */
  vacuous: boolean;
}

export interface EvidenceState {
  workspaceFingerprint: string;
  policyFingerprint: string;
  failed: string[];
  inputMismatches: string[];
}

export interface StatusResult {
  state: "green" | "red" | "stale" | "running" | "missing" | string;
  set: string | null;
  reason: string;
  current: EvidenceState | null;
  recovery: string | null;
}

export interface SelectedSensor {
  name: string;
  reason: string;
}

export interface ExplainResult {
  set: string | null;
  selectionMode: string;
  changedFiles: string[];
  selected: SelectedSensor[];
  skipped: SelectedSensor[];
  discoveryError: string | null;
  since: string | null;
  baseSha: string | null;
  headSha: string | null;
  mergeBaseSha: string | null;
}

export interface StrikeInfo {
  id: number;
  signature: string;
  scope: string;
  attemptCount: number;
  taskId: number | null;
  message: string | null;
  createdAt: number | null;
}

export interface TaskRecord {
  id: number;
  title: string;
  status: string;
  parentId: number | null;
  method: string | null;
  subtaskIndex: number;
  precondition: string | null;
  createdAt: number | null;
  updatedAt: number | null;
}

export interface TaskSummary {
  pending: number;
  inProgress: number;
  done: number;
  failed: number;
}

export interface TaskList {
  summary: TaskSummary;
  tasks: TaskRecord[];
}

export interface TaskExport {
  exportedAt: number;
  summary: TaskSummary;
  tasks: TaskRecord[];
}

export interface CliVersion {
  name: string;
  version: string;
  commit: string | null;
  commitDate: string | null;
  dirty: boolean;
  /** Envelope schema revision this CLI reports; the SDK requires 1. */
  sdkSchemaVersion: number | null;
}

export interface HarnessClientOptions {
  /** Binary path or command name; defaults to $DO_HARNESS_BIN then "do-harness". */
  binary?: string;
  /** Repository root passed as --root. */
  root?: string | null;
  /**
   * Bytes of stdout and of stderr to capture, per stream, before the child is
   * killed and `OutputLimitError` is raised. Raise it for large task exports;
   * defaults to `DEFAULT_MAX_BUFFER`.
   */
  maxBuffer?: number;
}

export interface VerifyOptions {
  signalSet?: string;
  strict?: boolean;
  changed?: boolean;
  since?: string;
  failFast?: boolean;
  only?: string[];
  exclude?: string[];
  jobs?: number;
  extra?: string[];
}

export interface StatusOptions {
  signalSet?: string;
  evidence?: string;
  since?: string;
  extra?: string[];
}

export interface ExplainOptions {
  signalSet?: string;
  changed?: boolean;
  since?: string;
  extra?: string[];
}

export interface ErrorsListOptions {
  taskId?: string;
  scope?: string;
  extra?: string[];
}

export interface TaskListOptions {
  status?: "pending" | "in_progress" | "completed" | "failed" | string;
  method?: string;
  parent?: string;
  extra?: string[];
}

export class HarnessClient {
  constructor(options?: HarnessClientOptions);
  verify(options?: VerifyOptions): VerifyResult;
  status(options?: StatusOptions): StatusResult;
  explain(options?: ExplainOptions): ExplainResult;
  errorsList(options?: ErrorsListOptions): StrikeInfo[];
  taskList(options?: TaskListOptions): TaskList;
  taskExport(options?: { extra?: string[] }): TaskExport;
  version(): CliVersion;
  /** Fail closed when the installed CLI is from a different release line. */
  assertSchemaCompatible(): CliVersion;
}

export function parseSensorResult(obj: unknown): SensorResult;
export function parseVerifyResult(obj: unknown): VerifyResult;
export function parseStatusResult(obj: unknown): StatusResult;
export function parseExplainResult(obj: unknown): ExplainResult;
export function parseStrikeInfo(obj: unknown): StrikeInfo;
export function parseTaskList(obj: unknown): TaskList;
export function parseTaskExport(obj: unknown): TaskExport;
export function parseCliVersion(obj: unknown): CliVersion;
