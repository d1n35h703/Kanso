export interface AiInboxSuggestion {
  entity_type: EntityType | "unknown" | string;
  title: string;
  creator?: string | null;
  year?: number | null;
  confidence: number;
  reason: string;
  alternatives?: string[];
  provider: string;
}

export interface TelegramPayload {
  raw_text?: string;
  detected_url?: string;
  command?: string;
  telegram_message_id?: number;
  telegram_user_id?: number;
  telegram_date?: number;
  ai_suggestion?: AiInboxSuggestion;
  [key: string]: unknown;
}

export interface AutoSortItemOutcome {
  source: string;
  external_id: string;
  action: "auto_saved" | "needs_review" | "skipped" | "error";
  entity_type: string | null;
  entity_id: string | null;
  title: string | null;
  confidence: number;
  reason: string;
  alternatives: string[];
  provider: string;
}

export interface AutoSortSummary {
  processed_count: number;
  auto_saved_count: number;
  needs_review_count: number;
  skipped_count: number;
  used_openrouter: boolean;
  openrouter_error: string | null;
  items: AutoSortItemOutcome[];
}

export interface OpenRouterConfig {
  has_api_key: boolean;
  model: string;
  auto_sort_on_sync: boolean;
}

export type ReviewStatus = "pending_review" | "approved" | "rejected";

export type EntityType =
  | "website"
  | "project"
  | "idea"
  | "game"
  | "movie"
  | "series"
  | "anime"
  | "book";

export interface SyncInboxItem {
  source: string;
  external_id: string;
  payload: TelegramPayload;
  review_status: ReviewStatus;
  user_notes: string | null;
  user_tags: string | null;
  converted_entity_type: EntityType | string | null;
  converted_entity_id: string | null;
  seq: number | null;
  created_at: string;
}

export interface SyncStateInfo {
  last_local_durable_seq: number;
  last_cloud_confirmed_seq: number;
  is_locked: boolean;
  pending_review_count: number;
  total_inbox_count: number;
}

export interface SyncSummary {
  status: "success" | "up_to_date" | "skipped_locked" | "partial_success" | "failed";
  pulled_count: number;
  inserted_count: number;
  duplicates_count: number;
  previous_watermark: number;
  new_watermark: number;
  pages_processed: number;
  error_message: string | null;
}

export interface ConvertCaptureResult {
  source: string;
  external_id: string;
  entity_type: EntityType | string;
  entity_id: string;
}

export interface ActiveConflictRecord {
  id: string;
  entity_type: EntityType | string;
  entity_id: string;
  base_version: number;
  local_version: number;
  remote_version: number;
  local_payload: Record<string, any>;
  remote_payload: Record<string, any>;
  field_diff: Record<string, { local: any; remote: any }>;
  remote_device_id: string;
  remote_timestamp: number;
  resolution_status: "pending" | "resolved_local" | "resolved_remote" | "resolved_merged";
  created_at: string;
}

export type ConflictResolutionStrategy =
  | { type: "keep_local" }
  | { type: "accept_remote" }
  | { type: "manual_merge"; fields: Record<string, any> };

export interface ResolveConflictInput {
  conflict_id: string;
  expected_local_version: number;
  expected_remote_version: number;
  strategy: ConflictResolutionStrategy;
}

export interface ConflictResolutionResult {
  conflict_id: string;
  entity_type: string;
  entity_id: string;
  resolution_status: string;
  resolved_version: number;
  new_mutation_id: string;
}
