-- V6__sync_inbox_conversion_tracking.sql
-- Add conversion tracking columns to link approved captures to permanent library entities
ALTER TABLE sync_inbox ADD COLUMN converted_entity_type TEXT;
ALTER TABLE sync_inbox ADD COLUMN converted_entity_id TEXT;

CREATE INDEX IF NOT EXISTS idx_sync_inbox_converted ON sync_inbox(converted_entity_type, converted_entity_id);
