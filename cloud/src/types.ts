export interface Env {
  DB: D1Database;
  TELEGRAM_WEBHOOK_SECRET: string;
  TELEGRAM_OWNER_ID: string;
  SYNC_BEARER_TOKEN: string;
}

export interface TelegramUser {
  id: number;
  is_bot?: boolean;
  first_name?: string;
  last_name?: string;
  username?: string;
}

export interface TelegramChat {
  id: number;
  type: string;
}

export interface TelegramMessage {
  message_id: number;
  from?: TelegramUser;
  chat: TelegramChat;
  date: number;
  text?: string;
  caption?: string;
  reply_to_message?: {
    message_id: number;
    text?: string;
  };
}

export interface TelegramUpdate {
  update_id: number;
  message?: TelegramMessage;
  edited_message?: TelegramMessage;
  channel_post?: TelegramMessage;
}

export interface GenericCapturePayload {
  raw_text: string;
  detected_url?: string;
  command?: string;
  telegram_message_id?: number;
  telegram_user_id?: number;
  telegram_date?: number;
  [key: string]: unknown;
}

export interface GenericCaptureRow {
  seq: number;
  source: string;
  external_id: string;
  payload: string;
  received_at: number;
  confirmed_at?: number | null;
}

export interface PullResponse {
  captures: Array<{
    seq: number;
    source: string;
    external_id: string;
    payload: GenericCapturePayload;
    received_at: number;
  }>;
  after: number;
  limit: number;
  server_head_seq: number;
  has_more: boolean;
  // Phase 7 entity replication delta pull properties
  mutations?: EntityMutationDto[];
  mutations_after?: number;
  server_head_mutation_seq?: number;
  has_more_mutations?: boolean;
}

export interface ConfirmRequest {
  consumer_id: string;
  confirmed_seq?: number;
  confirmed_mutation_seq?: number;
}

export interface ConfirmResponse {
  consumer_id: string;
  confirmed_seq?: number;
  confirmed_mutation_seq?: number;
  confirmed_at: number;
  status: "confirmed";
}

// ============================================================================
// Phase 7 Two-Way Entity Replication Types (ADR 008)
// ============================================================================

export type EntityType =
  | "website"
  | "idea"
  | "project"
  | "game"
  | "movie"
  | "series"
  | "anime"
  | "book";

export type OutboxOperationType = "create" | "update" | "delete";

export interface EntityMutationInput {
  mutation_id: string;
  entity_type: string;
  entity_id: string;
  operation: OutboxOperationType;
  base_version: number;
  version: number;
  sync_hash: string;
  payload: Record<string, unknown> | string;
}

export interface SyncPushRequest {
  device_id: string;
  client_timestamp?: number;
  mutations: EntityMutationInput[];
}

export interface ConflictDetail {
  mutation_id: string;
  entity_type: string;
  entity_id: string;
  client_base_version: number;
  server_current_version: number;
  server_last_device_id: string;
  server_payload: unknown;
  reason?: string;
}

export interface SyncPushSuccessResponse {
  status: "success";
  applied_mutation_ids: string[];
  server_head_mutation_seq: number;
}

export interface SyncPushConflictResponse {
  status: "conflict_detected";
  applied_mutation_ids: string[];
  conflicts: ConflictDetail[];
  server_head_mutation_seq: number;
}

export type SyncPushResponse = SyncPushSuccessResponse | SyncPushConflictResponse;

export interface EntityMutationRow {
  mutation_seq: number;
  mutation_id: string;
  device_id: string;
  entity_type: string;
  entity_id: string;
  operation: string;
  base_version: number;
  version: number;
  sync_hash: string;
  payload: string;
  created_at: number;
}

export interface EntityMutationDto {
  mutation_seq: number;
  mutation_id: string;
  device_id: string;
  entity_type: string;
  entity_id: string;
  operation: OutboxOperationType;
  base_version: number;
  version: number;
  sync_hash: string;
  payload: unknown;
  created_at: number;
}

export interface EntityStateRow {
  entity_type: string;
  entity_id: string;
  current_version: number;
  last_mutation_seq: number;
  last_device_id: string;
  sync_hash: string;
  is_deleted: number;
  payload: string;
  updated_at: number;
}
