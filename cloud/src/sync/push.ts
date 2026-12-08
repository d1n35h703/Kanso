import {
  ConflictDetail,
  EntityMutationInput,
  EntityStateRow,
  Env,
  SyncPushConflictResponse,
  SyncPushRequest,
  SyncPushSuccessResponse
} from "../types";
import { validateSyncBearerToken } from "../auth";
import { computeSha256, toCanonicalJson } from "./canonical";

const VALID_ENTITY_TYPES = new Set([
  "website",
  "idea",
  "project",
  "game",
  "movie",
  "series",
  "anime",
  "book"
]);

const VALID_OPERATIONS = new Set(["create", "update", "delete"]);
const UUID_V4_REGEX = /^[0-9a-f]{8}-[0-9a-f]{4}-4[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$/i;
const HASH_REGEX = /^[0-9a-f]{64}$/i;

export async function handleSyncPush(request: Request, env: Env): Promise<Response> {
  if (request.method !== "POST") {
    return new Response(JSON.stringify({ error: "method_not_allowed" }), {
      status: 405,
      headers: { "Content-Type": "application/json" }
    });
  }

  // 1. Bearer Token Authentication
  if (!validateSyncBearerToken(request, env)) {
    return new Response(JSON.stringify({ error: "unauthorized" }), {
      status: 401,
      headers: { "Content-Type": "application/json" }
    });
  }

  // 2. Payload size guard (max 2MB — enforce on both Content-Length and actual body bytes)
  const MAX_PAYLOAD_BYTES = 2 * 1024 * 1024;
  const contentLength = request.headers.get("Content-Length");
  if (contentLength && parseInt(contentLength, 10) > MAX_PAYLOAD_BYTES) {
    return new Response(JSON.stringify({ error: "payload_too_large", message: "Request body exceeds 2MB limit" }), {
      status: 413,
      headers: { "Content-Type": "application/json" }
    });
  }

  let body: SyncPushRequest;
  try {
    const rawBuf = await request.arrayBuffer();
    if (rawBuf.byteLength > MAX_PAYLOAD_BYTES) {
      return new Response(JSON.stringify({ error: "payload_too_large", message: "Request body exceeds 2MB limit" }), {
        status: 413,
        headers: { "Content-Type": "application/json" }
      });
    }
    body = JSON.parse(new TextDecoder().decode(rawBuf));
  } catch {
    return new Response(JSON.stringify({ error: "invalid_json_payload" }), {
      status: 400,
      headers: { "Content-Type": "application/json" }
    });
  }

  // 3. Request shape validation
  if (!body || typeof body !== "object") {
    return new Response(JSON.stringify({ error: "invalid_request_body" }), {
      status: 400,
      headers: { "Content-Type": "application/json" }
    });
  }

  const { device_id, mutations } = body;
  const rawDeviceId = typeof device_id === "string" ? device_id.trim() : "";
  if (!rawDeviceId || !UUID_V4_REGEX.test(rawDeviceId)) {
    return new Response(JSON.stringify({
      error: "invalid_device_id",
      message: `device_id must be a valid UUID v4 string; received: '${device_id}'`
    }), {
      status: 400,
      headers: { "Content-Type": "application/json" }
    });
  }
  const canonicalDeviceId = rawDeviceId.toLowerCase();

  if (!Array.isArray(mutations)) {
    return new Response(JSON.stringify({ error: "invalid_mutations_array", message: "mutations must be an array" }), {
      status: 400,
      headers: { "Content-Type": "application/json" }
    });
  }

  if (mutations.length > 50) {
    return new Response(JSON.stringify({ error: "batch_limit_exceeded", message: "Batch cannot exceed 50 mutations" }), {
      status: 400,
      headers: { "Content-Type": "application/json" }
    });
  }

  try {
    // 4. Query current server head mutation sequence
    const headRow = await env.DB.prepare(
      "SELECT value AS head_seq FROM bridge_metadata WHERE key = 'last_entity_mutation_seq'"
    ).first();
    let serverHeadSeq = headRow && typeof headRow.head_seq === "number" ? headRow.head_seq : 0;

    if (mutations.length === 0) {
      const emptySuccess: SyncPushSuccessResponse = {
        status: "success",
        applied_mutation_ids: [],
        server_head_mutation_seq: serverHeadSeq
      };
      return new Response(JSON.stringify(emptySuccess), {
        status: 200,
        headers: { "Content-Type": "application/json" }
      });
    }

    // 5. Validate individual mutations (structure, types, canonical hash)
    const normalizedMutations: Array<EntityMutationInput & { canonicalPayload: string }> = [];
    const seenBatchMutationIds = new Set<string>();

    for (const m of mutations) {
      if (!m || typeof m !== "object") {
        return new Response(JSON.stringify({ error: "invalid_mutation_item", message: "Mutation must be an object" }), {
          status: 400,
          headers: { "Content-Type": "application/json" }
        });
      }

      const rawMutationId = typeof m.mutation_id === "string" ? m.mutation_id.trim() : "";
      if (!rawMutationId || !UUID_V4_REGEX.test(rawMutationId)) {
        return new Response(JSON.stringify({ error: "invalid_mutation_id", message: `Invalid UUID: '${m.mutation_id}'` }), {
          status: 400,
          headers: { "Content-Type": "application/json" }
        });
      }
      const canonicalMutationId = rawMutationId.toLowerCase();

      if (seenBatchMutationIds.has(canonicalMutationId)) {
        return new Response(JSON.stringify({
          error: "duplicate_mutation_id_in_batch",
          message: `mutation_id '${canonicalMutationId}' appears multiple times in batch`
        }), {
          status: 400,
          headers: { "Content-Type": "application/json" }
        });
      }
      seenBatchMutationIds.add(canonicalMutationId);

      const entityType = String(m.entity_type || "").trim().toLowerCase();
      if (!VALID_ENTITY_TYPES.has(entityType)) {
        return new Response(JSON.stringify({ error: "unsupported_entity_type", message: `Unsupported entity type: '${m.entity_type}'` }), {
          status: 400,
          headers: { "Content-Type": "application/json" }
        });
      }

      const entityId = String(m.entity_id || "").trim();
      if (!entityId) {
        return new Response(JSON.stringify({ error: "invalid_entity_id", message: "entity_id must not be empty" }), {
          status: 400,
          headers: { "Content-Type": "application/json" }
        });
      }

      const operation = String(m.operation || "").trim().toLowerCase() as EntityMutationInput["operation"];
      if (!VALID_OPERATIONS.has(operation)) {
        return new Response(JSON.stringify({ error: "invalid_operation", message: `Invalid operation: '${m.operation}'` }), {
          status: 400,
          headers: { "Content-Type": "application/json" }
        });
      }

      if (typeof m.base_version !== "number" || !Number.isInteger(m.base_version) || m.base_version < 0) {
        return new Response(JSON.stringify({ error: "invalid_base_version", message: "base_version must be a non-negative integer" }), {
          status: 400,
          headers: { "Content-Type": "application/json" }
        });
      }

      if (typeof m.version !== "number" || !Number.isInteger(m.version) || m.version < 1) {
        return new Response(JSON.stringify({ error: "invalid_version", message: "version must be an integer >= 1" }), {
          status: 400,
          headers: { "Content-Type": "application/json" }
        });
      }

      if (operation === "create" && (m.base_version !== 0 || m.version !== 1)) {
        return new Response(JSON.stringify({ error: "invalid_version_for_create", message: "Create operation requires base_version=0 and version=1" }), {
          status: 400,
          headers: { "Content-Type": "application/json" }
        });
      }

      if (operation !== "create" && m.version <= m.base_version) {
        return new Response(JSON.stringify({ error: "invalid_version_progression", message: "version must be strictly greater than base_version" }), {
          status: 400,
          headers: { "Content-Type": "application/json" }
        });
      }

      const syncHash = String(m.sync_hash || "").trim().toLowerCase();
      if (!HASH_REGEX.test(syncHash)) {
        return new Response(JSON.stringify({ error: "invalid_sync_hash_format", message: "sync_hash must be a 64-character hex string" }), {
          status: 400,
          headers: { "Content-Type": "application/json" }
        });
      }

      // Canonical payload formatting & SHA-256 verification
      let parsedPayload: unknown;
      if (typeof m.payload === "string") {
        try {
          parsedPayload = JSON.parse(m.payload);
        } catch {
          return new Response(JSON.stringify({ error: "invalid_payload_json", message: "Payload string is not valid JSON" }), {
            status: 400,
            headers: { "Content-Type": "application/json" }
          });
        }
      } else if (typeof m.payload === "object" && m.payload !== null) {
        parsedPayload = m.payload;
      } else {
        return new Response(JSON.stringify({ error: "invalid_payload", message: "Payload must be an object or JSON string" }), {
          status: 400,
          headers: { "Content-Type": "application/json" }
        });
      }

      const canonicalPayload = toCanonicalJson(parsedPayload);
      const computedHash = await computeSha256(canonicalPayload);

      if (computedHash.toLowerCase() !== syncHash) {
        return new Response(JSON.stringify({
          error: "hash_mismatch",
          message: `Provided sync_hash '${syncHash}' does not match computed SHA-256 '${computedHash}' for mutation '${m.mutation_id}'`
        }), {
          status: 400,
          headers: { "Content-Type": "application/json" }
        });
      }

      normalizedMutations.push({
        ...m,
        mutation_id: canonicalMutationId,
        entity_type: entityType,
        entity_id: entityId,
        operation,
        sync_hash: syncHash,
        canonicalPayload
      });
    }

    // 6. Optimistic Concurrency, Idempotency & Conflict Check
    const conflicts: ConflictDetail[] = [];
    const appliedMutationIds: string[] = [];
    const mutationsToInsert: Array<EntityMutationInput & { canonicalPayload: string }> = [];
    const statesToUpsert: Array<{
      mutation_id: string;
      entity_type: string;
      entity_id: string;
      version: number;
      sync_hash: string;
      is_deleted: number;
      payload: string;
      operation: string;
      base_version: number;
    }> = [];

    const now = Math.floor(Date.now() / 1000);

    const pendingStates = new Map<string, EntityStateRow>();

    for (const m of normalizedMutations) {
      // 6a. Idempotency check: mutation_id already logged?
      const existingMut = await env.DB.prepare(
        "SELECT mutation_id, entity_type, entity_id, operation, sync_hash FROM entity_mutations WHERE mutation_id = ?"
      ).bind(m.mutation_id).first<{
        mutation_id: string;
        entity_type: string;
        entity_id: string;
        operation: string;
        sync_hash: string;
      }>();

      if (existingMut) {
        // Identical replay: idempotent success without duplicate execution
        if (
          existingMut.entity_type === m.entity_type &&
          existingMut.entity_id === m.entity_id &&
          existingMut.operation === m.operation &&
          existingMut.sync_hash === m.sync_hash
        ) {
          appliedMutationIds.push(m.mutation_id);
          continue;
        }

        // Mutation ID reused with conflicting content: reject safely
        return new Response(JSON.stringify({
          error: "mutation_id_reuse_conflict",
          message: `mutation_id '${m.mutation_id}' was already recorded with different content`
        }), {
          status: 400,
          headers: { "Content-Type": "application/json" }
        });
      }

      // 6b. Current remote state check (respecting pending transitions from earlier mutations in this batch)
      const entityKey = `${m.entity_type}:${m.entity_id}`;
      const stateRow = pendingStates.has(entityKey)
        ? pendingStates.get(entityKey)!
        : await env.DB.prepare(
            "SELECT entity_type, entity_id, current_version, last_mutation_seq, last_device_id, sync_hash, is_deleted, payload FROM entity_states WHERE entity_type = ? AND entity_id = ?"
          ).bind(m.entity_type, m.entity_id).first<EntityStateRow>();

      if (!stateRow) {
        // Entity does not exist remotely
        if (m.operation === "create") {
          // Valid create
          mutationsToInsert.push(m);
          statesToUpsert.push({
            mutation_id: m.mutation_id,
            entity_type: m.entity_type,
            entity_id: m.entity_id,
            version: m.version,
            sync_hash: m.sync_hash,
            is_deleted: 0,
            payload: m.canonicalPayload,
            operation: "create",
            base_version: 0
          });
          pendingStates.set(entityKey, {
            entity_type: m.entity_type,
            entity_id: m.entity_id,
            current_version: m.version,
            last_mutation_seq: 0,
            last_device_id: canonicalDeviceId,
            sync_hash: m.sync_hash,
            is_deleted: 0,
            payload: m.canonicalPayload,
            updated_at: now
          });
          appliedMutationIds.push(m.mutation_id);
        } else {
          // Update or delete targeting nonexistent entity
          conflicts.push({
            mutation_id: m.mutation_id,
            entity_type: m.entity_type,
            entity_id: m.entity_id,
            client_base_version: m.base_version,
            server_current_version: 0,
            server_last_device_id: "",
            server_payload: null,
            reason: "entity_not_found"
          });
        }
      } else {
        // Entity exists remotely
        const isDeleted = stateRow.is_deleted === 1;

        // Anti-Resurrection Guard: deleted entities cannot be updated or recreated
        if (isDeleted && m.operation !== "delete") {
          let serverPayload: unknown = null;
          try {
            serverPayload = JSON.parse(stateRow.payload);
          } catch {
            serverPayload = stateRow.payload;
          }

          conflicts.push({
            mutation_id: m.mutation_id,
            entity_type: m.entity_type,
            entity_id: m.entity_id,
            client_base_version: m.base_version,
            server_current_version: stateRow.current_version,
            server_last_device_id: stateRow.last_device_id,
            server_payload: serverPayload,
            reason: "entity_deleted"
          });
          continue;
        }

        if (m.operation === "create") {
          // Entity already exists remotely: duplicate create conflict
          let serverPayload: unknown = null;
          try {
            serverPayload = JSON.parse(stateRow.payload);
          } catch {
            serverPayload = stateRow.payload;
          }

          conflicts.push({
            mutation_id: m.mutation_id,
            entity_type: m.entity_type,
            entity_id: m.entity_id,
            client_base_version: m.base_version,
            server_current_version: stateRow.current_version,
            server_last_device_id: stateRow.last_device_id,
            server_payload: serverPayload,
            reason: "entity_already_exists"
          });
          continue;
        }

        // Operation is update or delete
        if (m.base_version === stateRow.current_version) {
          // Optimistic concurrency check passed!
          mutationsToInsert.push(m);
          statesToUpsert.push({
            mutation_id: m.mutation_id,
            entity_type: m.entity_type,
            entity_id: m.entity_id,
            version: m.version,
            sync_hash: m.sync_hash,
            is_deleted: m.operation === "delete" ? 1 : 0,
            payload: m.canonicalPayload,
            operation: m.operation,
            base_version: stateRow.current_version
          });
          pendingStates.set(entityKey, {
            entity_type: m.entity_type,
            entity_id: m.entity_id,
            current_version: m.version,
            last_mutation_seq: 0,
            last_device_id: canonicalDeviceId,
            sync_hash: m.sync_hash,
            is_deleted: m.operation === "delete" ? 1 : 0,
            payload: m.canonicalPayload,
            updated_at: now
          });
          appliedMutationIds.push(m.mutation_id);
        } else {
          // Base version mismatch! Check identical-content hash optimization
          if (m.sync_hash === stateRow.sync_hash && m.operation === "update") {
            // Content is identical: no conflict, remote already in desired state
            appliedMutationIds.push(m.mutation_id);
          } else {
            // Genuine divergence: report 409 conflict
            let serverPayload: unknown = null;
            try {
              serverPayload = JSON.parse(stateRow.payload);
            } catch {
              serverPayload = stateRow.payload;
            }

            conflicts.push({
              mutation_id: m.mutation_id,
              entity_type: m.entity_type,
              entity_id: m.entity_id,
              client_base_version: m.base_version,
              server_current_version: stateRow.current_version,
              server_last_device_id: stateRow.last_device_id,
              server_payload: serverPayload,
              reason: "version_mismatch"
            });
          }
        }
      }
    }

    // 7. Atomic Push Result: If ANY conflict detected, rollback completely
    if (conflicts.length > 0) {
      const conflictResponse: SyncPushConflictResponse = {
        status: "conflict_detected",
        applied_mutation_ids: [],
        conflicts,
        server_head_mutation_seq: serverHeadSeq
      };
      return new Response(JSON.stringify(conflictResponse), {
        status: 409,
        headers: { "Content-Type": "application/json" }
      });
    }

    // 8. Commit All Operations Atomically in D1 Batch (interleaving mutation + state updates so triggers see pending transitions)
    if (mutationsToInsert.length > 0) {
      const d1Statements: D1PreparedStatement[] = [];

      for (let i = 0; i < mutationsToInsert.length; i++) {
        const m = mutationsToInsert[i];
        const s = statesToUpsert[i];

        d1Statements.push(
          env.DB.prepare(
            `INSERT INTO entity_mutations (
              mutation_id, device_id, entity_type, entity_id, operation,
              base_version, version, sync_hash, payload, created_at
            ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)`
          ).bind(
            m.mutation_id,
            canonicalDeviceId,
            m.entity_type,
            m.entity_id,
            m.operation,
            m.base_version,
            m.version,
            m.sync_hash,
            m.canonicalPayload,
            now
          )
        );

        if (s.operation === "create") {
          d1Statements.push(
            env.DB.prepare(
              `INSERT INTO entity_states (
                entity_type, entity_id, current_version, last_mutation_seq,
                last_device_id, sync_hash, is_deleted, payload, updated_at
              ) VALUES (?, ?, ?, COALESCE((SELECT mutation_seq FROM entity_mutations WHERE mutation_id = ?), 0), ?, ?, ?, ?, ?)`
            ).bind(
              s.entity_type,
              s.entity_id,
              s.version,
              s.mutation_id,
              canonicalDeviceId,
              s.sync_hash,
              s.is_deleted,
              s.payload,
              now
            )
          );
        } else {
          // Conditional update: ensures concurrent push cannot overwrite if version advanced
          d1Statements.push(
            env.DB.prepare(
              `UPDATE entity_states
                  SET current_version = ?,
                      last_mutation_seq = COALESCE((SELECT mutation_seq FROM entity_mutations WHERE mutation_id = ?), last_mutation_seq),
                      last_device_id = ?,
                      sync_hash = ?,
                      is_deleted = ?,
                      payload = ?,
                      updated_at = ?
                WHERE entity_type = ? AND entity_id = ? AND current_version = ?`
            ).bind(
              s.version,
              s.mutation_id,
              canonicalDeviceId,
              s.sync_hash,
              s.is_deleted,
              s.payload,
              now,
              s.entity_type,
              s.entity_id,
              s.base_version
            )
          );
        }
      }

      // Record device cursor activity
      d1Statements.push(
        env.DB.prepare(
          `INSERT INTO device_cursors (device_id, last_acked_mutation_seq, updated_at)
           VALUES (?, 0, ?)
           ON CONFLICT(device_id) DO UPDATE SET updated_at = excluded.updated_at`
        ).bind(canonicalDeviceId, now)
      );

      // Execute all statements within a single atomic D1 transaction
      try {
        await env.DB.batch(d1Statements);
      } catch (batchErr: unknown) {
        const errMsg = batchErr instanceof Error ? batchErr.message : String(batchErr);
        if (errMsg.includes("concurrency_conflict")) {
          // A concurrent push committed ahead of this request!
          // Re-query latest entity states to construct the approved 409 Conflict response
          const conflictDetails: ConflictDetail[] = [];
          for (const m of mutationsToInsert) {
            const stateRow = await env.DB.prepare(
              "SELECT entity_type, entity_id, current_version, last_device_id, payload FROM entity_states WHERE entity_type = ? AND entity_id = ?"
            ).bind(m.entity_type, m.entity_id).first<EntityStateRow>();

            let serverPayload: unknown = null;
            if (stateRow) {
              try {
                serverPayload = JSON.parse(stateRow.payload);
              } catch {
                serverPayload = stateRow.payload;
              }
            }

            conflictDetails.push({
              mutation_id: m.mutation_id,
              entity_type: m.entity_type,
              entity_id: m.entity_id,
              client_base_version: m.base_version,
              server_current_version: stateRow ? stateRow.current_version : 0,
              server_last_device_id: stateRow ? stateRow.last_device_id : "",
              server_payload: serverPayload,
              reason: errMsg.includes("is deleted")
                ? "entity_deleted"
                : errMsg.includes("already exists")
                ? "entity_already_exists"
                : "version_mismatch"
            });
          }

          const currentHeadRow = await env.DB.prepare(
            "SELECT value AS head_seq FROM bridge_metadata WHERE key = 'last_entity_mutation_seq'"
          ).first<{ head_seq: number }>();
          const currentHead = currentHeadRow && typeof currentHeadRow.head_seq === "number" ? currentHeadRow.head_seq : serverHeadSeq;

          const conflictResponse: SyncPushConflictResponse = {
            status: "conflict_detected",
            applied_mutation_ids: [],
            conflicts: conflictDetails,
            server_head_mutation_seq: currentHead
          };

          return new Response(JSON.stringify(conflictResponse), {
            status: 409,
            headers: { "Content-Type": "application/json" }
          });
        }
        throw batchErr;
      }

      // Refetch updated server head mutation sequence
      const updatedHeadRow = await env.DB.prepare(
        "SELECT value AS head_seq FROM bridge_metadata WHERE key = 'last_entity_mutation_seq'"
      ).first();
      serverHeadSeq = updatedHeadRow && typeof updatedHeadRow.head_seq === "number" ? updatedHeadRow.head_seq : serverHeadSeq;
    } else if (appliedMutationIds.length > 0) {
      // Record device cursor activity for identical-content fast-forward pushes
      await env.DB.prepare(
        `INSERT INTO device_cursors (device_id, last_acked_mutation_seq, updated_at)
         VALUES (?, 0, ?)
         ON CONFLICT(device_id) DO UPDATE SET updated_at = excluded.updated_at`
      ).bind(canonicalDeviceId, now).run();
    }

    const successResponse: SyncPushSuccessResponse = {
      status: "success",
      applied_mutation_ids: appliedMutationIds,
      server_head_mutation_seq: serverHeadSeq
    };

    return new Response(JSON.stringify(successResponse), {
      status: 200,
      headers: { "Content-Type": "application/json" }
    });
  } catch (err: unknown) {
    console.error("[SyncPush] Internal error:", err);
    return new Response(JSON.stringify({
      error: "push_failed",
      message: "An internal error occurred while processing mutations."
    }), {
      status: 500,
      headers: { "Content-Type": "application/json" }
    });
  }
}
