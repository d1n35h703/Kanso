import {
  ConflictDetail,
  EntityMutationInput,
  EntityStateRow,
  Env,
  SyncPushConflictResponse,
  SyncPushRequest,
  SyncPushSuccessResponse
} from "../types";
import { computeSha256, toCanonicalJson } from "./canonical";
import {
  isValidUuidV4,
  jsonResponse,
  parseJsonBodyWithLimit,
  requireMethodAndAuth,
  safeJsonParse
} from "./http";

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
const HASH_REGEX = /^[0-9a-f]{64}$/i;

type NormalizedMutation = EntityMutationInput & { canonicalPayload: string };

interface ExistingMutationRow {
  mutation_id: string;
  entity_type: string;
  entity_id: string;
  operation: string;
  sync_hash: string;
}

interface StateUpsert {
  mutation_id: string;
  entity_type: string;
  entity_id: string;
  version: number;
  sync_hash: string;
  is_deleted: number;
  payload: string;
  operation: string;
  base_version: number;
}

async function validateAndNormalizeMutations(
  mutations: unknown[]
): Promise<{ ok: true; items: NormalizedMutation[] } | { ok: false; response: Response }> {
  const normalizedMutations: NormalizedMutation[] = [];
  const seenBatchMutationIds = new Set<string>();

  for (const raw of mutations) {
    if (!raw || typeof raw !== "object") {
      return {
        ok: false,
        response: jsonResponse(
          { error: "invalid_mutation_item", message: "Mutation must be an object" },
          400
        )
      };
    }

    const m = raw as EntityMutationInput;
    const rawMutationId = typeof m.mutation_id === "string" ? m.mutation_id.trim() : "";
    if (!rawMutationId || !isValidUuidV4(rawMutationId)) {
      return {
        ok: false,
        response: jsonResponse(
          { error: "invalid_mutation_id", message: `Invalid UUID: '${m.mutation_id}'` },
          400
        )
      };
    }
    const canonicalMutationId = rawMutationId.toLowerCase();

    if (seenBatchMutationIds.has(canonicalMutationId)) {
      return {
        ok: false,
        response: jsonResponse(
          {
            error: "duplicate_mutation_id_in_batch",
            message: `mutation_id '${canonicalMutationId}' appears multiple times in batch`
          },
          400
        )
      };
    }
    seenBatchMutationIds.add(canonicalMutationId);

    const entityType = String(m.entity_type || "").trim().toLowerCase();
    if (!VALID_ENTITY_TYPES.has(entityType)) {
      return {
        ok: false,
        response: jsonResponse(
          { error: "unsupported_entity_type", message: `Unsupported entity type: '${m.entity_type}'` },
          400
        )
      };
    }

    const entityId = String(m.entity_id || "").trim();
    if (!entityId) {
      return {
        ok: false,
        response: jsonResponse(
          { error: "invalid_entity_id", message: "entity_id must not be empty" },
          400
        )
      };
    }

    const operation = String(m.operation || "").trim().toLowerCase() as EntityMutationInput["operation"];
    if (!VALID_OPERATIONS.has(operation)) {
      return {
        ok: false,
        response: jsonResponse(
          { error: "invalid_operation", message: `Invalid operation: '${m.operation}'` },
          400
        )
      };
    }

    if (typeof m.base_version !== "number" || !Number.isInteger(m.base_version) || m.base_version < 0) {
      return {
        ok: false,
        response: jsonResponse(
          { error: "invalid_base_version", message: "base_version must be a non-negative integer" },
          400
        )
      };
    }

    if (typeof m.version !== "number" || !Number.isInteger(m.version) || m.version < 1) {
      return {
        ok: false,
        response: jsonResponse(
          { error: "invalid_version", message: "version must be an integer >= 1" },
          400
        )
      };
    }

    if (operation === "create" && (m.base_version !== 0 || m.version !== 1)) {
      return {
        ok: false,
        response: jsonResponse(
          {
            error: "invalid_version_for_create",
            message: "Create operation requires base_version=0 and version=1"
          },
          400
        )
      };
    }

    if (operation !== "create" && m.version <= m.base_version) {
      return {
        ok: false,
        response: jsonResponse(
          {
            error: "invalid_version_progression",
            message: "version must be strictly greater than base_version"
          },
          400
        )
      };
    }

    const syncHash = String(m.sync_hash || "").trim().toLowerCase();
    if (!HASH_REGEX.test(syncHash)) {
      return {
        ok: false,
        response: jsonResponse(
          { error: "invalid_sync_hash_format", message: "sync_hash must be a 64-character hex string" },
          400
        )
      };
    }

    let parsedPayload: unknown;
    if (typeof m.payload === "string") {
      try {
        parsedPayload = JSON.parse(m.payload);
      } catch {
        return {
          ok: false,
          response: jsonResponse(
            { error: "invalid_payload_json", message: "Payload string is not valid JSON" },
            400
          )
        };
      }
    } else if (typeof m.payload === "object" && m.payload !== null) {
      parsedPayload = m.payload;
    } else {
      return {
        ok: false,
        response: jsonResponse(
          { error: "invalid_payload", message: "Payload must be an object or JSON string" },
          400
        )
      };
    }

    const canonicalPayload = toCanonicalJson(parsedPayload);
    const computedHash = await computeSha256(canonicalPayload);

    if (computedHash.toLowerCase() !== syncHash) {
      return {
        ok: false,
        response: jsonResponse(
          {
            error: "hash_mismatch",
            message: `Provided sync_hash '${syncHash}' does not match computed SHA-256 '${computedHash}' for mutation '${m.mutation_id}'`
          },
          400
        )
      };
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

  return { ok: true, items: normalizedMutations };
}

async function prefetchBatchState(
  env: Env,
  normalizedMutations: NormalizedMutation[]
): Promise<{
  serverHeadSeq: number;
  existingMutations: Map<string, ExistingMutationRow>;
  existingStates: Map<string, EntityStateRow>;
}> {
  // Collect unique entity keys to avoid duplicate state queries
  const uniqueEntities: Array<{ key: string; entity_type: string; entity_id: string }> = [];
  const seenEntityKeys = new Set<string>();
  for (const m of normalizedMutations) {
    const key = `${m.entity_type}:${m.entity_id}`;
    if (!seenEntityKeys.has(key)) {
      seenEntityKeys.add(key);
      uniqueEntities.push({ key, entity_type: m.entity_type, entity_id: m.entity_id });
    }
  }

  // Single batched D1 round-trip: [headSeq, ...existingMutations, ...existingStates]
  const statements: D1PreparedStatement[] = [
    env.DB.prepare(
      "SELECT value AS head_seq FROM bridge_metadata WHERE key = 'last_entity_mutation_seq'"
    )
  ];

  for (const m of normalizedMutations) {
    statements.push(
      env.DB.prepare(
        "SELECT mutation_id, entity_type, entity_id, operation, sync_hash FROM entity_mutations WHERE mutation_id = ?"
      ).bind(m.mutation_id)
    );
  }

  for (const e of uniqueEntities) {
    statements.push(
      env.DB.prepare(
        "SELECT entity_type, entity_id, current_version, last_mutation_seq, last_device_id, sync_hash, is_deleted, payload FROM entity_states WHERE entity_type = ? AND entity_id = ?"
      ).bind(e.entity_type, e.entity_id)
    );
  }

  const results = await env.DB.batch(statements);
  const headRow = (results[0]?.results?.[0] ?? null) as { head_seq?: unknown } | null;
  const serverHeadSeq = headRow && typeof headRow.head_seq === "number" ? headRow.head_seq : 0;

  const existingMutations = new Map<string, ExistingMutationRow>();
  for (let i = 0; i < normalizedMutations.length; i++) {
    const row = (results[1 + i]?.results?.[0] ?? null) as ExistingMutationRow | null;
    if (row) {
      existingMutations.set(normalizedMutations[i].mutation_id, row);
    }
  }

  const existingStates = new Map<string, EntityStateRow>();
  const stateOffset = 1 + normalizedMutations.length;
  for (let i = 0; i < uniqueEntities.length; i++) {
    const row = (results[stateOffset + i]?.results?.[0] ?? null) as EntityStateRow | null;
    if (row) {
      existingStates.set(uniqueEntities[i].key, row);
    }
  }

  return { serverHeadSeq, existingMutations, existingStates };
}

function makeConflict(
  m: NormalizedMutation,
  stateRow: EntityStateRow | null,
  reason: ConflictDetail["reason"]
): ConflictDetail {
  return {
    mutation_id: m.mutation_id,
    entity_type: m.entity_type,
    entity_id: m.entity_id,
    client_base_version: m.base_version,
    server_current_version: stateRow ? stateRow.current_version : 0,
    server_last_device_id: stateRow ? stateRow.last_device_id : "",
    server_payload: stateRow ? safeJsonParse<unknown>(stateRow.payload, stateRow.payload) : null,
    reason
  };
}

function evaluateBatchMutations(
  normalizedMutations: NormalizedMutation[],
  existingMutations: Map<string, ExistingMutationRow>,
  existingStates: Map<string, EntityStateRow>,
  canonicalDeviceId: string,
  now: number
):
  | {
      ok: true;
      conflicts: ConflictDetail[];
      appliedMutationIds: string[];
      mutationsToInsert: NormalizedMutation[];
      statesToUpsert: StateUpsert[];
    }
  | { ok: false; response: Response } {
  const conflicts: ConflictDetail[] = [];
  const appliedMutationIds: string[] = [];
  const mutationsToInsert: NormalizedMutation[] = [];
  const statesToUpsert: StateUpsert[] = [];
  const pendingStates = new Map<string, EntityStateRow>(existingStates);

  for (const m of normalizedMutations) {
    // Idempotency check
    const existingMut = existingMutations.get(m.mutation_id);
    if (existingMut) {
      if (
        existingMut.entity_type === m.entity_type &&
        existingMut.entity_id === m.entity_id &&
        existingMut.operation === m.operation &&
        existingMut.sync_hash === m.sync_hash
      ) {
        appliedMutationIds.push(m.mutation_id);
        continue;
      }

      return {
        ok: false,
        response: jsonResponse(
          {
            error: "mutation_id_reuse_conflict",
            message: `mutation_id '${m.mutation_id}' was already recorded with different content`
          },
          400
        )
      };
    }

    const entityKey = `${m.entity_type}:${m.entity_id}`;
    const stateRow = pendingStates.get(entityKey) ?? null;

    if (!stateRow) {
      if (m.operation === "create") {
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
        conflicts.push(makeConflict(m, null, "entity_not_found"));
      }
      continue;
    }

    const isDeleted = stateRow.is_deleted === 1;
    if (isDeleted && m.operation !== "delete") {
      conflicts.push(makeConflict(m, stateRow, "entity_deleted"));
      continue;
    }

    if (m.operation === "create") {
      conflicts.push(makeConflict(m, stateRow, "entity_already_exists"));
      continue;
    }

    if (m.base_version === stateRow.current_version) {
      const nextIsDeleted = m.operation === "delete" ? 1 : 0;
      mutationsToInsert.push(m);
      statesToUpsert.push({
        mutation_id: m.mutation_id,
        entity_type: m.entity_type,
        entity_id: m.entity_id,
        version: m.version,
        sync_hash: m.sync_hash,
        is_deleted: nextIsDeleted,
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
        is_deleted: nextIsDeleted,
        payload: m.canonicalPayload,
        updated_at: now
      });
      appliedMutationIds.push(m.mutation_id);
    } else if (m.sync_hash === stateRow.sync_hash && m.operation === "update") {
      // Identical-content fast-forward: remote already in desired state
      appliedMutationIds.push(m.mutation_id);
    } else {
      conflicts.push(makeConflict(m, stateRow, "version_mismatch"));
    }
  }

  return { ok: true, conflicts, appliedMutationIds, mutationsToInsert, statesToUpsert };
}

function buildCommitStatements(
  env: Env,
  mutationsToInsert: NormalizedMutation[],
  statesToUpsert: StateUpsert[],
  canonicalDeviceId: string,
  now: number
): D1PreparedStatement[] {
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

  d1Statements.push(
    env.DB.prepare(
      `INSERT INTO device_cursors (device_id, last_acked_mutation_seq, updated_at)
       VALUES (?, 0, ?)
       ON CONFLICT(device_id) DO UPDATE SET updated_at = excluded.updated_at`
    ).bind(canonicalDeviceId, now)
  );

  return d1Statements;
}

async function buildConcurrencyConflictResponse(
  env: Env,
  mutationsToInsert: NormalizedMutation[],
  errMsg: string,
  fallbackHeadSeq: number
): Promise<Response> {
  // Single batched D1 round-trip to fetch all conflicting entity states + current head seq
  const statements: D1PreparedStatement[] = mutationsToInsert.map((m) =>
    env.DB.prepare(
      "SELECT entity_type, entity_id, current_version, last_device_id, payload FROM entity_states WHERE entity_type = ? AND entity_id = ?"
    ).bind(m.entity_type, m.entity_id)
  );
  statements.push(
    env.DB.prepare(
      "SELECT value AS head_seq FROM bridge_metadata WHERE key = 'last_entity_mutation_seq'"
    )
  );

  const results = await env.DB.batch(statements);
  const reason: ConflictDetail["reason"] = errMsg.includes("is deleted")
    ? "entity_deleted"
    : errMsg.includes("already exists")
      ? "entity_already_exists"
      : "version_mismatch";

  const conflictDetails: ConflictDetail[] = mutationsToInsert.map((m, idx) => {
    const stateRow = (results[idx]?.results?.[0] ?? null) as EntityStateRow | null;
    return makeConflict(m, stateRow, reason);
  });

  const headRow = (results[mutationsToInsert.length]?.results?.[0] ?? null) as {
    head_seq?: unknown;
  } | null;
  const currentHead =
    headRow && typeof headRow.head_seq === "number" ? headRow.head_seq : fallbackHeadSeq;

  const conflictResponse: SyncPushConflictResponse = {
    status: "conflict_detected",
    applied_mutation_ids: [],
    conflicts: conflictDetails,
    server_head_mutation_seq: currentHead
  };
  return jsonResponse(conflictResponse, 409);
}

export async function handleSyncPush(request: Request, env: Env): Promise<Response> {
  const authError = requireMethodAndAuth(request, env, "POST");
  if (authError) return authError;

  const parsed = await parseJsonBodyWithLimit<SyncPushRequest>(request);
  if (!parsed.ok) return parsed.response;
  const body = parsed.data;

  if (!body || typeof body !== "object") {
    return jsonResponse({ error: "invalid_request_body" }, 400);
  }

  const { device_id, mutations } = body;
  const rawDeviceId = typeof device_id === "string" ? device_id.trim() : "";
  if (!rawDeviceId || !isValidUuidV4(rawDeviceId)) {
    return jsonResponse(
      {
        error: "invalid_device_id",
        message: `device_id must be a valid UUID v4 string; received: '${device_id}'`
      },
      400
    );
  }
  const canonicalDeviceId = rawDeviceId.toLowerCase();

  if (!Array.isArray(mutations)) {
    return jsonResponse(
      { error: "invalid_mutations_array", message: "mutations must be an array" },
      400
    );
  }

  if (mutations.length > 50) {
    return jsonResponse(
      { error: "batch_limit_exceeded", message: "Batch cannot exceed 50 mutations" },
      400
    );
  }

  try {
    if (mutations.length === 0) {
      const headRow = await env.DB.prepare(
        "SELECT value AS head_seq FROM bridge_metadata WHERE key = 'last_entity_mutation_seq'"
      ).first<{ head_seq?: number }>();
      const serverHeadSeq =
        headRow && typeof headRow.head_seq === "number" ? headRow.head_seq : 0;
      const emptySuccess: SyncPushSuccessResponse = {
        status: "success",
        applied_mutation_ids: [],
        server_head_mutation_seq: serverHeadSeq
      };
      return jsonResponse(emptySuccess, 200);
    }

    const validation = await validateAndNormalizeMutations(mutations);
    if (!validation.ok) return validation.response;
    const normalizedMutations = validation.items;

    const { serverHeadSeq: initialHeadSeq, existingMutations, existingStates } =
      await prefetchBatchState(env, normalizedMutations);
    let serverHeadSeq = initialHeadSeq;

    const now = Math.floor(Date.now() / 1000);
    const evaluation = evaluateBatchMutations(
      normalizedMutations,
      existingMutations,
      existingStates,
      canonicalDeviceId,
      now
    );
    if (!evaluation.ok) return evaluation.response;

    const { conflicts, appliedMutationIds, mutationsToInsert, statesToUpsert } = evaluation;

    if (conflicts.length > 0) {
      const conflictResponse: SyncPushConflictResponse = {
        status: "conflict_detected",
        applied_mutation_ids: [],
        conflicts,
        server_head_mutation_seq: serverHeadSeq
      };
      return jsonResponse(conflictResponse, 409);
    }

    if (mutationsToInsert.length > 0) {
      const d1Statements = buildCommitStatements(
        env,
        mutationsToInsert,
        statesToUpsert,
        canonicalDeviceId,
        now
      );

      try {
        await env.DB.batch(d1Statements);
      } catch (batchErr: unknown) {
        const errMsg = batchErr instanceof Error ? batchErr.message : String(batchErr);
        if (errMsg.includes("concurrency_conflict")) {
          return await buildConcurrencyConflictResponse(
            env,
            mutationsToInsert,
            errMsg,
            serverHeadSeq
          );
        }
        throw batchErr;
      }

      const updatedHeadRow = await env.DB.prepare(
        "SELECT value AS head_seq FROM bridge_metadata WHERE key = 'last_entity_mutation_seq'"
      ).first<{ head_seq?: number }>();
      serverHeadSeq =
        updatedHeadRow && typeof updatedHeadRow.head_seq === "number"
          ? updatedHeadRow.head_seq
          : serverHeadSeq;
    } else if (appliedMutationIds.length > 0) {
      await env.DB.prepare(
        `INSERT INTO device_cursors (device_id, last_acked_mutation_seq, updated_at)
         VALUES (?, 0, ?)
         ON CONFLICT(device_id) DO UPDATE SET updated_at = excluded.updated_at`
      )
        .bind(canonicalDeviceId, now)
        .run();
    }

    const successResponse: SyncPushSuccessResponse = {
      status: "success",
      applied_mutation_ids: appliedMutationIds,
      server_head_mutation_seq: serverHeadSeq
    };
    return jsonResponse(successResponse, 200);
  } catch (err: unknown) {
    console.error("[SyncPush] Internal error:", err);
    return jsonResponse(
      {
        error: "push_failed",
        message: "An internal error occurred while processing mutations."
      },
      500
    );
  }
}
