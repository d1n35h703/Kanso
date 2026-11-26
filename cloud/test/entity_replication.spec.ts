import { describe, it, expect, beforeEach } from "vitest";
import { env } from "cloudflare:test";
import { initDatabase, clearDatabase, dispatch } from "./helper";
import { toCanonicalJson, computeSha256 } from "../src/sync/canonical";
import { EntityType } from "../src/types";
import migration0001 from "../migrations/0001_simplified_watermark_schema.sql?raw";
import migration0002 from "../migrations/0002_two_way_sync_mutations.sql?raw";

describe("Phase 7 Stage 7.2: Entity Replication Store & Push/Pull API", () => {
  beforeEach(async () => {
    await initDatabase();
    await clearDatabase();
  });

  const AUTH_HEADER = {
    Authorization: "Bearer test-sync-bearer-token",
    "Content-Type": "application/json"
  };

  // Standard ADR 008 UUID v4 Test Device Identifiers
  const TEST_DEVICE_ID = "00000000-0000-4000-8000-000000000001";
  const TEST_DEVICE_A  = "00000000-0000-4000-8000-00000000000a";
  const TEST_DEVICE_B  = "00000000-0000-4000-8000-00000000000b";
  const TEST_DEVICE_C  = "00000000-0000-4000-8000-00000000000c";

  async function createMutationInput(params: {
    mutation_id?: string;
    entity_type: EntityType | string;
    entity_id: string;
    operation: "create" | "update" | "delete";
    base_version: number;
    version: number;
    payload: Record<string, unknown>;
  }) {
    const mutationId = params.mutation_id || crypto.randomUUID();
    const canonicalPayload = toCanonicalJson(params.payload);
    const syncHash = await computeSha256(canonicalPayload);

    return {
      mutation_id: mutationId,
      entity_type: params.entity_type,
      entity_id: params.entity_id,
      operation: params.operation,
      base_version: params.base_version,
      version: params.version,
      sync_hash: syncHash,
      payload: params.payload
    };
  }

  function parseSqlStatements(sql: string): string[] {
    const statements: string[] = [];
    let current = "";
    let inBeginEnd = false;

    for (const line of sql.split("\n")) {
      const trimmed = line.trim();
      if (trimmed.startsWith("--") && !inBeginEnd) continue;

      current += line + "\n";

      if (/\bBEGIN\b/i.test(trimmed)) {
        inBeginEnd = true;
      }
      if (/\bEND;\s*$/i.test(trimmed)) {
        inBeginEnd = false;
        statements.push(current.trim());
        current = "";
      } else if (!inBeginEnd && trimmed.endsWith(";")) {
        statements.push(current.trim());
        current = "";
      }
    }
    if (current.trim().length > 0) {
      statements.push(current.trim());
    }
    return statements.filter((s) => s.length > 0);
  }

  // ==========================================================================
  // Area 1: Same-Base Concurrency, Conditional Writes & Idempotency
  // ==========================================================================
  describe("1. Same-Base Concurrency, Conditional Writes & Idempotency", () => {
    it("determines winner and loser for concurrent pushes using same base_version, returning 409 and rolling back loser", async () => {
      const entityId = crypto.randomUUID();

      // Seed entity at version 1
      const createMut = await createMutationInput({
        entity_type: "website",
        entity_id: entityId,
        operation: "create",
        base_version: 0,
        version: 1,
        payload: { title: "Base Title", url: "https://example.com" }
      });

      const seedRes = await dispatch(new Request("http://localhost/api/v1/sync/push", {
        method: "POST",
        headers: AUTH_HEADER,
        body: JSON.stringify({ device_id: TEST_DEVICE_ID, mutations: [createMut] })
      }));
      expect(seedRes.status).toBe(200);

      // Prepare two concurrent updates for the exact same entity and base_version 1
      const updateMutA = await createMutationInput({
        entity_type: "website",
        entity_id: entityId,
        operation: "update",
        base_version: 1,
        version: 2,
        payload: { title: "Device A Edit", url: "https://example.com" }
      });

      const updateMutB = await createMutationInput({
        entity_type: "website",
        entity_id: entityId,
        operation: "update",
        base_version: 1,
        version: 2,
        payload: { title: "Device B Edit", url: "https://example.com" }
      });

      const pushReqA = new Request("http://localhost/api/v1/sync/push", {
        method: "POST",
        headers: AUTH_HEADER,
        body: JSON.stringify({ device_id: TEST_DEVICE_A, mutations: [updateMutA] })
      });

      const pushReqB = new Request("http://localhost/api/v1/sync/push", {
        method: "POST",
        headers: AUTH_HEADER,
        body: JSON.stringify({ device_id: TEST_DEVICE_B, mutations: [updateMutB] })
      });

      // Dispatch both concurrently
      const [resA, resB] = await Promise.all([dispatch(pushReqA), dispatch(pushReqB)]);

      const statuses = [resA.status, resB.status];
      expect(statuses).toContain(200);
      expect(statuses).toContain(409);

      const winnerRes = resA.status === 200 ? resA : resB;
      const loserRes = resA.status === 409 ? resA : resB;
      const winningMut = resA.status === 200 ? updateMutA : updateMutB;
      const losingMut = resA.status === 409 ? updateMutA : updateMutB;
      const winningDeviceId = resA.status === 200 ? TEST_DEVICE_A : TEST_DEVICE_B;

      const winnerBody = await winnerRes.json() as any;
      expect(winnerBody.status).toBe("success");
      expect(winnerBody.applied_mutation_ids).toEqual([winningMut.mutation_id]);

      const loserBody = await loserRes.json() as any;
      expect(loserBody.status).toBe("conflict_detected");
      expect(loserBody.applied_mutation_ids).toEqual([]);
      expect(loserBody.conflicts.length).toBe(1);
      expect(loserBody.conflicts[0].mutation_id).toBe(losingMut.mutation_id);
      expect(loserBody.conflicts[0].client_base_version).toBe(1);
      expect(loserBody.conflicts[0].server_current_version).toBe(2);
      expect(loserBody.conflicts[0].server_last_device_id).toBe(winningDeviceId);

      // Verify D1 state after collision:
      // 1. entity_mutations has EXACTLY 2 rows (initial create + winning update)
      const mutRows = await env.DB.prepare(
        "SELECT * FROM entity_mutations WHERE entity_id = ?"
      ).bind(entityId).all();
      expect(mutRows.results.length).toBe(2);
      expect(mutRows.results.map((r: any) => r.mutation_id)).not.toContain(losingMut.mutation_id);

      // 2. High-water mark advanced only once for the winner (total 2)
      const headMeta = await env.DB.prepare(
        "SELECT value FROM bridge_metadata WHERE key = 'last_entity_mutation_seq'"
      ).first<{ value: number }>();
      expect(headMeta?.value).toBe(2);

      // 3. entity_states version is 2 with winner's device_id
      const stateRow = await env.DB.prepare(
        "SELECT * FROM entity_states WHERE entity_id = ?"
      ).bind(entityId).first<any>();
      expect(stateRow?.current_version).toBe(2);
      expect(stateRow?.last_device_id).toBe(winningDeviceId);

      // 4. device_cursors has only winner's cursor registered
      const losingCursor = await env.DB.prepare(
        "SELECT * FROM device_cursors WHERE device_id = ?"
      ).bind(resA.status === 409 ? TEST_DEVICE_A : TEST_DEVICE_B).first();
      expect(losingCursor).toBeNull();
    });

    it("proves a conditional write affecting zero rows cannot leave a partially accepted batch (batch aborts at database level)", async () => {
      const entityId = crypto.randomUUID();

      // Seed entity at version 2
      const createMut = await createMutationInput({
        entity_type: "idea",
        entity_id: entityId,
        operation: "create",
        base_version: 0,
        version: 1,
        payload: { title: "V1 Idea" }
      });
      await dispatch(new Request("http://localhost/api/v1/sync/push", {
        method: "POST",
        headers: AUTH_HEADER,
        body: JSON.stringify({ device_id: TEST_DEVICE_ID, mutations: [createMut] })
      }));

      const advanceMut = await createMutationInput({
        entity_type: "idea",
        entity_id: entityId,
        operation: "update",
        base_version: 1,
        version: 2,
        payload: { title: "V2 Idea" }
      });
      await dispatch(new Request("http://localhost/api/v1/sync/push", {
        method: "POST",
        headers: AUTH_HEADER,
        body: JSON.stringify({ device_id: TEST_DEVICE_ID, mutations: [advanceMut] })
      }));

      // Directly attempt a multi-statement batch where the update targets stale base_version 1 (affects 0 rows)
      const staleMutationId = crypto.randomUUID();
      const testBatch = [
        env.DB.prepare(
          `INSERT INTO entity_mutations (
            mutation_id, device_id, entity_type, entity_id, operation,
            base_version, version, sync_hash, payload, created_at
          ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)`
        ).bind(
          staleMutationId,
          TEST_DEVICE_A,
          "idea",
          entityId,
          "update",
          1, // Stale base_version!
          3,
          "a".repeat(64),
          "{}",
          1732400000
        ),
        env.DB.prepare(
          `UPDATE entity_states
              SET current_version = 3, updated_at = 1732400000
            WHERE entity_type = 'idea' AND entity_id = ? AND current_version = 1` // Matches 0 rows!
        ).bind(entityId)
      ];

      // Must reject with database trigger abort, preventing the preceding INSERT from committing
      await expect(env.DB.batch(testBatch)).rejects.toThrow(/concurrency_conflict: base_version mismatch/);

      // Verify database rollback: the stale mutation was NOT logged in entity_mutations
      const staleCheck = await env.DB.prepare(
        "SELECT * FROM entity_mutations WHERE mutation_id = ?"
      ).bind(staleMutationId).first();
      expect(staleCheck).toBeNull();

      // Entity state remains at version 2
      const stateCheck = await env.DB.prepare(
        "SELECT current_version FROM entity_states WHERE entity_id = ?"
      ).bind(entityId).first<any>();
      expect(stateCheck?.current_version).toBe(2);
    });

    it("handles identical push replay idempotently without duplicate rows or sequence jumps", async () => {
      const entityId = crypto.randomUUID();
      const mutation = await createMutationInput({
        entity_type: "idea",
        entity_id: entityId,
        operation: "create",
        base_version: 0,
        version: 1,
        payload: { title: "Idempotency Test" }
      });

      const pushReq = () => new Request("http://localhost/api/v1/sync/push", {
        method: "POST",
        headers: AUTH_HEADER,
        body: JSON.stringify({ device_id: TEST_DEVICE_ID, mutations: [mutation] })
      });

      const res1 = await dispatch(pushReq());
      expect(res1.status).toBe(200);
      const body1 = await res1.json() as any;
      expect(body1.server_head_mutation_seq).toBe(1);

      const res2 = await dispatch(pushReq());
      expect(res2.status).toBe(200);
      const body2 = await res2.json() as any;
      expect(body2.applied_mutation_ids).toEqual([mutation.mutation_id]);
      expect(body2.server_head_mutation_seq).toBe(1);

      const mutRows = await env.DB.prepare("SELECT * FROM entity_mutations").all();
      expect(mutRows.results.length).toBe(1);
    });

    it("rejects mutation_id reuse with conflicting payload with 400 mutation_id_reuse_conflict", async () => {
      const mutationId = crypto.randomUUID();
      const mut1 = await createMutationInput({
        mutation_id: mutationId,
        entity_type: "idea",
        entity_id: "id-1",
        operation: "create",
        base_version: 0,
        version: 1,
        payload: { title: "Original" }
      });

      const res1 = await dispatch(new Request("http://localhost/api/v1/sync/push", {
        method: "POST",
        headers: AUTH_HEADER,
        body: JSON.stringify({ device_id: TEST_DEVICE_ID, mutations: [mut1] })
      }));
      expect(res1.status).toBe(200);

      const mut2 = await createMutationInput({
        mutation_id: mutationId,
        entity_type: "idea",
        entity_id: "id-1",
        operation: "create",
        base_version: 0,
        version: 1,
        payload: { title: "Conflicting Payload" }
      });

      const res2 = await dispatch(new Request("http://localhost/api/v1/sync/push", {
        method: "POST",
        headers: AUTH_HEADER,
        body: JSON.stringify({ device_id: TEST_DEVICE_ID, mutations: [mut2] })
      }));
      expect(res2.status).toBe(400);
      const body2 = await res2.json() as any;
      expect(body2).toHaveProperty("error", "mutation_id_reuse_conflict");
    });

    it("detects optimistic concurrency mismatch, returns 409 Conflict with remote snapshot, and rolls back batch", async () => {
      const entityId = crypto.randomUUID();

      const createMut = await createMutationInput({
        entity_type: "project",
        entity_id: entityId,
        operation: "create",
        base_version: 0,
        version: 1,
        payload: { name: "Original Name", status: "planned" }
      });
      await dispatch(new Request("http://localhost/api/v1/sync/push", {
        method: "POST",
        headers: AUTH_HEADER,
        body: JSON.stringify({ device_id: TEST_DEVICE_A, mutations: [createMut] })
      }));

      const updateMutA = await createMutationInput({
        entity_type: "project",
        entity_id: entityId,
        operation: "update",
        base_version: 1,
        version: 2,
        payload: { name: "Device A Name", status: "active" }
      });
      await dispatch(new Request("http://localhost/api/v1/sync/push", {
        method: "POST",
        headers: AUTH_HEADER,
        body: JSON.stringify({ device_id: TEST_DEVICE_A, mutations: [updateMutA] })
      }));

      const updateMutB = await createMutationInput({
        entity_type: "project",
        entity_id: entityId,
        operation: "update",
        base_version: 1, // Stale!
        version: 2,
        payload: { name: "Device B Conflicting Name", status: "paused" }
      });

      const conflictRes = await dispatch(new Request("http://localhost/api/v1/sync/push", {
        method: "POST",
        headers: AUTH_HEADER,
        body: JSON.stringify({ device_id: TEST_DEVICE_B, mutations: [updateMutB] })
      }));

      expect(conflictRes.status).toBe(409);
      const conflictBody = await conflictRes.json() as any;
      expect(conflictBody).toMatchObject({
        status: "conflict_detected",
        applied_mutation_ids: [],
        conflicts: [
          {
            mutation_id: updateMutB.mutation_id,
            entity_type: "project",
            entity_id: entityId,
            client_base_version: 1,
            server_current_version: 2,
            server_last_device_id: TEST_DEVICE_A,
            server_payload: { name: "Device A Name", status: "active" },
            reason: "version_mismatch"
          }
        ]
      });

      const bInMutations = await env.DB.prepare(
        "SELECT * FROM entity_mutations WHERE mutation_id = ?"
      ).bind(updateMutB.mutation_id).first();
      expect(bInMutations).toBeNull();
    });

    it("rejects updates to deleted entities with 409 Conflict (anti-resurrection tombstone guard)", async () => {
      const entityId = crypto.randomUUID();

      const createMut = await createMutationInput({
        entity_type: "website",
        entity_id: entityId,
        operation: "create",
        base_version: 0,
        version: 1,
        payload: { url: "https://deleted.com" }
      });
      await dispatch(new Request("http://localhost/api/v1/sync/push", {
        method: "POST",
        headers: AUTH_HEADER,
        body: JSON.stringify({ device_id: TEST_DEVICE_A, mutations: [createMut] })
      }));

      const deleteMut = await createMutationInput({
        entity_type: "website",
        entity_id: entityId,
        operation: "delete",
        base_version: 1,
        version: 2,
        payload: { url: "https://deleted.com" }
      });
      await dispatch(new Request("http://localhost/api/v1/sync/push", {
        method: "POST",
        headers: AUTH_HEADER,
        body: JSON.stringify({ device_id: TEST_DEVICE_A, mutations: [deleteMut] })
      }));

      const updateMut = await createMutationInput({
        entity_type: "website",
        entity_id: entityId,
        operation: "update",
        base_version: 2,
        version: 3,
        payload: { url: "https://deleted.com", title: "Resurrected" }
      });

      const res = await dispatch(new Request("http://localhost/api/v1/sync/push", {
        method: "POST",
        headers: AUTH_HEADER,
        body: JSON.stringify({ device_id: TEST_DEVICE_B, mutations: [updateMut] })
      }));

      expect(res.status).toBe(409);
      const body = await res.json() as any;
      expect(body.conflicts[0]).toMatchObject({
        entity_id: entityId,
        reason: "entity_deleted"
      });
    });

    it("honors identical-content hash optimization when version diverges but payload is identical", async () => {
      const entityId = crypto.randomUUID();
      const sharedPayload = { title: "Identical Content", tags: ["a", "b"] };

      // 1. Device A creates entity at version 1
      const createMut = await createMutationInput({
        entity_type: "idea",
        entity_id: entityId,
        operation: "create",
        base_version: 0,
        version: 1,
        payload: sharedPayload
      });
      await dispatch(new Request("http://localhost/api/v1/sync/push", {
        method: "POST",
        headers: AUTH_HEADER,
        body: JSON.stringify({ device_id: TEST_DEVICE_A, mutations: [createMut] })
      }));

      // 2. Device A updates entity to version 2 (with identical content hash)
      const advanceMut = await createMutationInput({
        entity_type: "idea",
        entity_id: entityId,
        operation: "update",
        base_version: 1,
        version: 2,
        payload: sharedPayload
      });
      await dispatch(new Request("http://localhost/api/v1/sync/push", {
        method: "POST",
        headers: AUTH_HEADER,
        body: JSON.stringify({ device_id: TEST_DEVICE_A, mutations: [advanceMut] })
      }));

      // Pre-condition: Device A cursor was inserted with initial last_acked_mutation_seq = 0
      const cursorA = await env.DB.prepare(
        "SELECT last_acked_mutation_seq, updated_at FROM device_cursors WHERE device_id = ?"
      ).bind(TEST_DEVICE_A).first<any>();
      expect(cursorA).toBeDefined();
      expect(cursorA.last_acked_mutation_seq).toBe(0);

      // Pre-seed Device B cursor with an existing acknowledged watermark of seq 1
      const initialAckSeq = 1;
      const initialTimestamp = 1000;
      await env.DB.prepare(
        "INSERT INTO device_cursors (device_id, last_acked_mutation_seq, updated_at) VALUES (?, ?, ?)"
      ).bind(TEST_DEVICE_B, initialAckSeq, initialTimestamp).run();

      const cursorBBefore = await env.DB.prepare(
        "SELECT last_acked_mutation_seq, updated_at FROM device_cursors WHERE device_id = ?"
      ).bind(TEST_DEVICE_B).first<any>();
      expect(cursorBBefore).toBeDefined();
      expect(cursorBBefore.last_acked_mutation_seq).toBe(initialAckSeq);

      // 3. Device B attempts to update with stale base_version: 1, but identical content hash
      const peerMut = await createMutationInput({
        entity_type: "idea",
        entity_id: entityId,
        operation: "update",
        base_version: 1, // Stale!
        version: 2,
        payload: sharedPayload // Identical hash
      });

      const res = await dispatch(new Request("http://localhost/api/v1/sync/push", {
        method: "POST",
        headers: AUTH_HEADER,
        body: JSON.stringify({ device_id: TEST_DEVICE_B, mutations: [peerMut] })
      }));

      // Must succeed with 200 OK (fast-forward, no conflict)
      expect(res.status).toBe(200);
      const body = await res.json() as any;
      expect(body.status).toBe("success");
      expect(body.applied_mutation_ids).toContain(peerMut.mutation_id);
      expect(body.server_head_mutation_seq).toBe(2);

      // Verify D1 state consistency:
      // Entity current_version remains at 2 (not bumped redundantly)
      const stateRow = await env.DB.prepare(
        "SELECT current_version, last_device_id, sync_hash FROM entity_states WHERE entity_id = ?"
      ).bind(entityId).first<any>();
      expect(stateRow?.current_version).toBe(2);
      expect(stateRow?.sync_hash).toBe(peerMut.sync_hash);

      // Mutation log contains only the 2 prior mutations (no duplicate logged)
      const mutCount = await env.DB.prepare("SELECT COUNT(*) AS c FROM entity_mutations WHERE entity_id = ?").bind(entityId).first<any>();
      expect(mutCount?.c).toBe(2);

      // Pushing device's cursor was updated to record activity (updated_at timestamp advanced),
      // but last_acked_mutation_seq MUST REMAIN UNCHANGED at initialAckSeq (seq 1).
      // Push operations must NEVER advance an acknowledgement watermark!
      const cursorBAfter = await env.DB.prepare(
        "SELECT last_acked_mutation_seq, updated_at FROM device_cursors WHERE device_id = ?"
      ).bind(TEST_DEVICE_B).first<any>();
      expect(cursorBAfter).toBeDefined();
      expect(cursorBAfter.last_acked_mutation_seq).toBe(cursorBBefore.last_acked_mutation_seq);
      expect(cursorBAfter.last_acked_mutation_seq).toBe(initialAckSeq);
      expect(cursorBAfter.updated_at).toBeGreaterThan(initialTimestamp);
    });
  });

  // ==========================================================================
  // Area 2: Atomic Failure Behavior & Rollback Proof
  // ==========================================================================
  describe("2. Atomic Failure Behavior & Rollback Proof", () => {
    it("proves transaction rollback after real D1 writes have begun via SQLite trigger abort in push batch", async () => {
      // 1. Create a deterministic failure trigger on device_cursors for a specific sentinel UUID
      const sentinelDeviceId = "ffffffff-ffff-4fff-bfff-fffffffffffa";
      await env.DB.prepare(`
        CREATE TRIGGER trg_test_abort_push_on_cursor
        BEFORE INSERT ON device_cursors
        FOR EACH ROW
        WHEN NEW.device_id = '${sentinelDeviceId}'
        BEGIN
          SELECT RAISE(ABORT, 'injected_real_d1_cursor_write_failure');
        END;
      `).run();

      const entityId = crypto.randomUUID();
      const mutation = await createMutationInput({
        entity_type: "website",
        entity_id: entityId,
        operation: "create",
        base_version: 0,
        version: 1,
        payload: { title: "Rollback Test Website" }
      });

      // Dispatch push. Statement 1 (entity_mutations) and Statement 2 (entity_states) execute first,
      // then Statement 3 (device_cursors) triggers RAISE(ABORT).
      const pushRes = await dispatch(new Request("http://localhost/api/v1/sync/push", {
        method: "POST",
        headers: AUTH_HEADER,
        body: JSON.stringify({ device_id: sentinelDeviceId, mutations: [mutation] })
      }));

      expect(pushRes.status).toBe(500);
      const errBody = await pushRes.json() as any;
      expect(errBody.error).toBe("push_failed");

      // Verify that earlier writes inside the batch were completely rolled back:
      const mutCheck = await env.DB.prepare("SELECT * FROM entity_mutations WHERE mutation_id = ?").bind(mutation.mutation_id).first();
      expect(mutCheck).toBeNull();

      const stateCheck = await env.DB.prepare("SELECT * FROM entity_states WHERE entity_id = ?").bind(entityId).first();
      expect(stateCheck).toBeNull();

      const headMeta = await env.DB.prepare("SELECT value FROM bridge_metadata WHERE key = 'last_entity_mutation_seq'").first<any>();
      expect(headMeta?.value).toBe(0);

      const cursorCheck = await env.DB.prepare("SELECT * FROM device_cursors WHERE device_id = ?").bind(sentinelDeviceId).first();
      expect(cursorCheck).toBeNull();

      // Clean up test trigger
      await env.DB.prepare("DROP TRIGGER IF EXISTS trg_test_abort_push_on_cursor").run();
    });

    it("proves transaction rollback after real D1 writes have begun via SQLite trigger abort in confirm batch", async () => {
      // Ingest unconfirmed capture
      await env.DB.prepare(
        "INSERT INTO captures (seq, source, external_id, payload, received_at) VALUES (?, ?, ?, ?, ?)"
      ).bind(1, "telegram", "cap-real-rollback", '{"text":"hello"}', 1732400000).run();

      // Create a deterministic failure trigger on device_cursors for a specific sentinel UUID
      const sentinelDeviceId = "ffffffff-ffff-4fff-bfff-fffffffffffb";
      await env.DB.prepare(`
        CREATE TRIGGER trg_test_abort_confirm_on_cursor
        BEFORE INSERT ON device_cursors
        FOR EACH ROW
        WHEN NEW.device_id = '${sentinelDeviceId}'
        BEGIN
          SELECT RAISE(ABORT, 'injected_real_d1_confirm_cursor_failure');
        END;
      `).run();

      // Call confirm with confirmed_seq=1 AND confirmed_mutation_seq=0
      // Statements 1-4 (consumer_watermarks, captures update) execute first, Statement 5 (device_cursors) triggers RAISE(ABORT).
      const confirmRes = await dispatch(new Request("http://localhost/api/v1/sync/confirm", {
        method: "POST",
        headers: AUTH_HEADER,
        body: JSON.stringify({
          consumer_id: sentinelDeviceId,
          confirmed_seq: 1,
          confirmed_mutation_seq: 0
        })
      }));

      expect(confirmRes.status).toBe(500);
      const errBody = await confirmRes.json() as any;
      expect(errBody.error).toBe("confirmation_failed");

      // Verify that earlier writes inside the batch were completely rolled back:
      const capCheck = await env.DB.prepare("SELECT confirmed_at FROM captures WHERE external_id = 'cap-real-rollback'").first<any>();
      expect(capCheck?.confirmed_at).toBeNull();

      const wmCheck = await env.DB.prepare("SELECT * FROM consumer_watermarks WHERE consumer_id = ?").bind(sentinelDeviceId).first();
      expect(wmCheck).toBeNull();

      const dcCheck = await env.DB.prepare("SELECT * FROM device_cursors WHERE device_id = ?").bind(sentinelDeviceId).first();
      expect(dcCheck).toBeNull();

      // Clean up test trigger
      await env.DB.prepare("DROP TRIGGER IF EXISTS trg_test_abort_confirm_on_cursor").run();
    });

    it("returns generic 500 error without leaking SQL diagnostics on internal database failure", async () => {
      const brokenEnv = {
        DB: {
          prepare: () => {
            throw new Error("D1_INTERNAL: syntax error in SQL table entity_mutations_internal_schema");
          },
          batch: async () => {
            throw new Error("D1_INTERNAL: syntax error in batch");
          }
        },
        TELEGRAM_WEBHOOK_SECRET: env.TELEGRAM_WEBHOOK_SECRET,
        TELEGRAM_OWNER_ID: env.TELEGRAM_OWNER_ID,
        SYNC_BEARER_TOKEN: env.SYNC_BEARER_TOKEN
      };

      const { default: worker } = await import("../src/index");
      const mutation = await createMutationInput({
        entity_type: "movie",
        entity_id: "m-1",
        operation: "create",
        base_version: 0,
        version: 1,
        payload: { title: "Inception" }
      });

      const res = await worker.fetch(new Request("http://localhost/api/v1/sync/push", {
        method: "POST",
        headers: AUTH_HEADER,
        body: JSON.stringify({ device_id: TEST_DEVICE_ID, mutations: [mutation] })
      }), brokenEnv as any);

      expect(res.status).toBe(500);
      const body = await res.json() as any;
      expect(body).toEqual({
        error: "push_failed",
        message: "An internal error occurred while processing mutations."
      });
      expect(JSON.stringify(body)).not.toContain("syntax error");
      expect(JSON.stringify(body)).not.toContain("entity_mutations_internal_schema");
    });
  });

  // ==========================================================================
  // Area 3: Forward-Only Migration Upgrade Path
  // ==========================================================================
  describe("3. Forward-Only Migration Upgrade Path", () => {
    it("applies 0001 then 0002 from raw SQL files on disk, proving Phase 6 tables/data and triggers remain intact", async () => {
      // 1. Tear down all tables to test genuine from-scratch migration application
      await env.DB.prepare("DROP TABLE IF EXISTS entity_mutations").run();
      await env.DB.prepare("DROP TABLE IF EXISTS entity_states").run();
      await env.DB.prepare("DROP TABLE IF EXISTS device_cursors").run();
      await env.DB.prepare("DROP TABLE IF EXISTS captures").run();
      await env.DB.prepare("DROP TABLE IF EXISTS consumer_watermarks").run();
      await env.DB.prepare("DROP TABLE IF EXISTS source_dedup_log").run();
      await env.DB.prepare("DROP TABLE IF EXISTS bridge_metadata").run();

      // 2. Apply 0001_simplified_watermark_schema.sql directly from raw migration file
      const statements0001 = parseSqlStatements(migration0001);
      expect(statements0001.length).toBeGreaterThan(5);
      for (const stmt of statements0001) {
        await env.DB.prepare(stmt).run();
      }

      // 3. Seed active Phase 6 data
      const now = Math.floor(Date.now() / 1000);
      await env.DB.prepare(`
        INSERT INTO captures (seq, source, external_id, payload, received_at, confirmed_at)
        VALUES (1, 'telegram', 'tg-seed-01', '{"text":"Phase 6 seeded capture"}', ?, ?)
      `).bind(now, now).run();

      await env.DB.prepare(`
        INSERT INTO consumer_watermarks (consumer_id, durable_upto, confirmed_at)
        VALUES ('laptop-main', 1, ?)
      `).bind(now).run();

      await env.DB.prepare(`
        INSERT INTO source_dedup_log (source, external_id, first_seen_at, expires_at)
        VALUES ('telegram', 'tg-seed-01', ?, ?)
      `).bind(now, now + 86400).run();

      const capHeadBefore = await env.DB.prepare("SELECT value FROM bridge_metadata WHERE key = 'last_issued_seq'").first<any>();
      expect(capHeadBefore?.value).toBe(1);

      // 4. Apply 0002_two_way_sync_mutations.sql directly from raw migration file over seeded Phase 6 data
      const statements0002 = parseSqlStatements(migration0002);
      expect(statements0002.length).toBeGreaterThan(5);
      for (const stmt of statements0002) {
        await env.DB.prepare(stmt).run();
      }

      // 5. Verify Phase 6 data was 100% preserved
      const capRow = await env.DB.prepare("SELECT * FROM captures WHERE external_id = 'tg-seed-01'").first<any>();
      expect(capRow).toBeDefined();
      expect(capRow.payload).toBe('{"text":"Phase 6 seeded capture"}');
      expect(capRow.confirmed_at).toBe(now);

      const wmRow = await env.DB.prepare("SELECT * FROM consumer_watermarks WHERE consumer_id = 'laptop-main'").first<any>();
      expect(wmRow?.durable_upto).toBe(1);

      const dedupRow = await env.DB.prepare("SELECT * FROM source_dedup_log WHERE external_id = 'tg-seed-01'").first();
      expect(dedupRow).toBeDefined();

      // 6. Verify Phase 6 advance trigger still functions post-upgrade
      await env.DB.prepare(`
        INSERT INTO captures (source, external_id, payload, received_at)
        VALUES ('telegram', 'tg-post-upgrade', '{"text":"New capture"}', ?)
      `).bind(now).run();

      const capHeadAfter = await env.DB.prepare("SELECT value FROM bridge_metadata WHERE key = 'last_issued_seq'").first<any>();
      expect(capHeadAfter?.value).toBe(2);

      // 7. Verify Phase 7 tables exist and metadata is initialized
      const stateCount = await env.DB.prepare("SELECT COUNT(*) AS c FROM entity_states").first<any>();
      expect(stateCount?.c).toBe(0);

      const mutCount = await env.DB.prepare("SELECT COUNT(*) AS c FROM entity_mutations").first<any>();
      expect(mutCount?.c).toBe(0);

      const cursorCount = await env.DB.prepare("SELECT COUNT(*) AS c FROM device_cursors").first<any>();
      expect(cursorCount?.c).toBe(0);

      const mutHead = await env.DB.prepare("SELECT value FROM bridge_metadata WHERE key = 'last_entity_mutation_seq'").first<any>();
      expect(mutHead?.value).toBe(0);

      // 8. Prove Phase 7 push functions on the upgraded database
      const testMut = await createMutationInput({
        entity_type: "website",
        entity_id: "upgraded-site-01",
        operation: "create",
        base_version: 0,
        version: 1,
        payload: { title: "Upgraded DB Site" }
      });

      const pushRes = await dispatch(new Request("http://localhost/api/v1/sync/push", {
        method: "POST",
        headers: AUTH_HEADER,
        body: JSON.stringify({ device_id: TEST_DEVICE_ID, mutations: [testMut] })
      }));
      expect(pushRes.status).toBe(200);

      const postUpgradeHead = await env.DB.prepare("SELECT value FROM bridge_metadata WHERE key = 'last_entity_mutation_seq'").first<any>();
      expect(postUpgradeHead?.value).toBe(1);
    });
  });

  // ==========================================================================
  // Area 4: Pull, Acknowledgement & Protocol Boundaries
  // ==========================================================================
  describe("4. Pull, Acknowledgement & Protocol Boundaries", () => {
    it("returns ordered mutations with gapless pagination across multiple pages", async () => {
      // Ingest 4 mutations
      for (let i = 1; i <= 4; i++) {
        const m = await createMutationInput({
          entity_type: "website",
          entity_id: `site-page-${i}`,
          operation: "create",
          base_version: 0,
          version: 1,
          payload: { title: `Page Item ${i}` }
        });
        await dispatch(new Request("http://localhost/api/v1/sync/push", {
          method: "POST",
          headers: AUTH_HEADER,
          body: JSON.stringify({ device_id: TEST_DEVICE_ID, mutations: [m] })
        }));
      }

      // Page 1: limit 2
      const resP1 = await dispatch(new Request("http://localhost/api/v1/sync/pull?mutations_after=0&mutations_limit=2", {
        method: "GET",
        headers: AUTH_HEADER
      }));
      const p1 = await resP1.json() as any;
      expect(p1.mutations.length).toBe(2);
      expect(p1.mutations[0].mutation_seq).toBe(1);
      expect(p1.mutations[1].mutation_seq).toBe(2);
      expect(p1.mutations_after).toBe(2);
      expect(p1.has_more_mutations).toBe(true);

      // Page 2: after 2, limit 2
      const resP2 = await dispatch(new Request("http://localhost/api/v1/sync/pull?mutations_after=2&mutations_limit=2", {
        method: "GET",
        headers: AUTH_HEADER
      }));
      const p2 = await resP2.json() as any;
      expect(p2.mutations.length).toBe(2);
      expect(p2.mutations[0].mutation_seq).toBe(3);
      expect(p2.mutations[1].mutation_seq).toBe(4);
      expect(p2.mutations_after).toBe(4);
      expect(p2.has_more_mutations).toBe(false); // No gaps, strictly ordered
    });

    it("filters out calling device mutations while advancing scan cursor to prevent cursor freeze", async () => {
      // Dev A pushes 2 mutations
      const mutA1 = await createMutationInput({
        entity_type: "website",
        entity_id: "w-devA-1",
        operation: "create",
        base_version: 0,
        version: 1,
        payload: { title: "A1" }
      });
      const mutA2 = await createMutationInput({
        entity_type: "website",
        entity_id: "w-devA-2",
        operation: "create",
        base_version: 0,
        version: 1,
        payload: { title: "A2" }
      });
      await dispatch(new Request("http://localhost/api/v1/sync/push", {
        method: "POST",
        headers: AUTH_HEADER,
        body: JSON.stringify({ device_id: TEST_DEVICE_A, mutations: [mutA1, mutA2] })
      }));

      // Dev B pushes 1 mutation
      const mutB1 = await createMutationInput({
        entity_type: "website",
        entity_id: "w-devB-1",
        operation: "create",
        base_version: 0,
        version: 1,
        payload: { title: "B1" }
      });
      await dispatch(new Request("http://localhost/api/v1/sync/push", {
        method: "POST",
        headers: AUTH_HEADER,
        body: JSON.stringify({ device_id: TEST_DEVICE_B, mutations: [mutB1] })
      }));

      // Dev A pulls with device_id=TEST_DEVICE_A
      const pullRes = await dispatch(new Request(`http://localhost/api/v1/sync/pull?mutations_after=0&mutations_limit=50&device_id=${TEST_DEVICE_A}`, {
        method: "GET",
        headers: AUTH_HEADER
      }));
      const pullBody = await pullRes.json() as any;

      // Returned array has ONLY Dev B mutation (A1 and A2 excluded)
      expect(pullBody.mutations.length).toBe(1);
      expect(pullBody.mutations[0].mutation_id).toBe(mutB1.mutation_id);
      expect(pullBody.mutations[0].device_id).toBe(TEST_DEVICE_B);

      // Scan cursor advances to 3 (highest scanned seq in batch), not frozen at 0
      expect(pullBody.mutations_after).toBe(3);
      expect(pullBody.server_head_mutation_seq).toBe(3);
      expect(pullBody.has_more_mutations).toBe(false);
    });

    it("rejects pull with malformed or non-v4 UUID device_id with 400 invalid_device_id", async () => {
      // 1. Non-UUID string
      const pullRes1 = await dispatch(new Request("http://localhost/api/v1/sync/pull?device_id=not-a-valid-uuid", {
        method: "GET",
        headers: AUTH_HEADER
      }));
      expect(pullRes1.status).toBe(400);
      expect((await pullRes1.json() as any).error).toBe("invalid_device_id");

      // 2. Non-v4 version nibble (version 1 instead of 4: xxxxxxxx-xxxx-1xxx-yxxx-xxxxxxxxxxxx)
      const pullRes2 = await dispatch(new Request("http://localhost/api/v1/sync/pull?device_id=33333333-3333-1333-8333-333333333333", {
        method: "GET",
        headers: AUTH_HEADER
      }));
      expect(pullRes2.status).toBe(400);
      expect((await pullRes2.json() as any).error).toBe("invalid_device_id");

      // 3. Non-RFC variant nibble (variant 2 instead of [89ab]: xxxxxxxx-xxxx-4xxx-2xxx-xxxxxxxxxxxx)
      const pullRes3 = await dispatch(new Request("http://localhost/api/v1/sync/pull?device_id=33333333-3333-4333-2333-333333333333", {
        method: "GET",
        headers: AUTH_HEADER
      }));
      expect(pullRes3.status).toBe(400);
      expect((await pullRes3.json() as any).error).toBe("invalid_device_id");
    });

    it("seamlessly returns both Phase 6 captures and Phase 7 mutations together", async () => {
      await env.DB.prepare(
        "INSERT INTO captures (source, external_id, payload, received_at) VALUES (?, ?, ?, ?)"
      ).bind("telegram", "cap-dual", '{"text":"hello capture"}', 1732400000).run();

      const mut = await createMutationInput({
        entity_type: "book",
        entity_id: "b-dual-1",
        operation: "create",
        base_version: 0,
        version: 1,
        payload: { title: "Dual Handbook" }
      });
      await dispatch(new Request("http://localhost/api/v1/sync/push", {
        method: "POST",
        headers: AUTH_HEADER,
        body: JSON.stringify({ device_id: TEST_DEVICE_ID, mutations: [mut] })
      }));

      const pullRes = await dispatch(new Request("http://localhost/api/v1/sync/pull?after=0&mutations_after=0", {
        method: "GET",
        headers: AUTH_HEADER
      }));
      expect(pullRes.status).toBe(200);
      const body = await pullRes.json() as any;

      expect(body.captures.length).toBe(1);
      expect(body.captures[0].external_id).toBe("cap-dual");
      expect(body.server_head_seq).toBe(1);

      expect(body.mutations.length).toBe(1);
      expect(body.mutations[0].mutation_id).toBe(mut.mutation_id);
      expect(body.server_head_mutation_seq).toBe(1);
    });

    it("proves capture-only confirmation does not mutate device_cursors, and entity-only confirm does not touch capture watermarks", async () => {
      // Seed 1 capture and 1 mutation
      await env.DB.prepare(
        "INSERT INTO captures (seq, source, external_id, payload, received_at) VALUES (?, ?, ?, ?, ?)"
      ).bind(1, "telegram", "cap-sep-01", '{"text":"test"}', 1732400000).run();

      const mut = await createMutationInput({
        entity_type: "game",
        entity_id: "g-sep-01",
        operation: "create",
        base_version: 0,
        version: 1,
        payload: { title: "Separation Game" }
      });
      await dispatch(new Request("http://localhost/api/v1/sync/push", {
        method: "POST",
        headers: AUTH_HEADER,
        body: JSON.stringify({ device_id: TEST_DEVICE_ID, mutations: [mut] })
      }));

      // 1. Confirm capture only with Phase 6 opaque consumer_id (e.g. 'laptop-main')
      const resCapOnly = await dispatch(new Request("http://localhost/api/v1/sync/confirm", {
        method: "POST",
        headers: AUTH_HEADER,
        body: JSON.stringify({
          consumer_id: "laptop-main",
          confirmed_seq: 1
        })
      }));
      expect(resCapOnly.status).toBe(200);
      const bodyCapOnly = await resCapOnly.json() as any;
      expect(bodyCapOnly.confirmed_seq).toBe(1);
      expect(bodyCapOnly.confirmed_mutation_seq).toBeUndefined();

      // Verify captures stamped and consumer_watermarks advanced
      const wm = await env.DB.prepare("SELECT durable_upto FROM consumer_watermarks WHERE consumer_id = 'laptop-main'").first<any>();
      expect(wm?.durable_upto).toBe(1);

      // Verify device_cursors was NOT inserted/updated
      const dcBefore = await env.DB.prepare("SELECT * FROM device_cursors WHERE device_id = 'laptop-main'").first();
      expect(dcBefore).toBeNull();

      // 2. Confirm entity mutation only with UUID v4 consumer_id
      const resMutOnly = await dispatch(new Request("http://localhost/api/v1/sync/confirm", {
        method: "POST",
        headers: AUTH_HEADER,
        body: JSON.stringify({
          consumer_id: TEST_DEVICE_ID,
          confirmed_mutation_seq: 1
        })
      }));
      expect(resMutOnly.status).toBe(200);
      const bodyMutOnly = await resMutOnly.json() as any;
      expect(bodyMutOnly.confirmed_mutation_seq).toBe(1);
      expect(bodyMutOnly.confirmed_seq).toBeUndefined();

      // Verify device_cursors was advanced for TEST_DEVICE_ID
      const dcAfter = await env.DB.prepare("SELECT last_acked_mutation_seq FROM device_cursors WHERE device_id = ?").bind(TEST_DEVICE_ID).first<any>();
      expect(dcAfter?.last_acked_mutation_seq).toBe(1);

      // Verify consumer_watermarks was unchanged
      const wmAfter = await env.DB.prepare("SELECT durable_upto FROM consumer_watermarks WHERE consumer_id = 'laptop-main'").first<any>();
      expect(wmAfter?.durable_upto).toBe(1);
    });

    it("proves acknowledgements are strictly monotonic and never regress durable watermarks", async () => {
      // Advance to seq 5 for captures and seq 5 for mutations
      await env.DB.prepare("UPDATE bridge_metadata SET value = 5 WHERE key = 'last_issued_seq'").run();
      await env.DB.prepare("UPDATE bridge_metadata SET value = 5 WHERE key = 'last_entity_mutation_seq'").run();

      await dispatch(new Request("http://localhost/api/v1/sync/confirm", {
        method: "POST",
        headers: AUTH_HEADER,
        body: JSON.stringify({
          consumer_id: TEST_DEVICE_ID,
          confirmed_seq: 5,
          confirmed_mutation_seq: 5
        })
      }));

      const wm1 = await env.DB.prepare("SELECT durable_upto FROM consumer_watermarks WHERE consumer_id = ?").bind(TEST_DEVICE_ID).first<any>();
      expect(wm1?.durable_upto).toBe(5);
      const dc1 = await env.DB.prepare("SELECT last_acked_mutation_seq FROM device_cursors WHERE device_id = ?").bind(TEST_DEVICE_ID).first<any>();
      expect(dc1?.last_acked_mutation_seq).toBe(5);

      // Send stale late confirmation with lower watermarks (seq 2)
      const staleRes = await dispatch(new Request("http://localhost/api/v1/sync/confirm", {
        method: "POST",
        headers: AUTH_HEADER,
        body: JSON.stringify({
          consumer_id: TEST_DEVICE_ID,
          confirmed_seq: 2,
          confirmed_mutation_seq: 2
        })
      }));
      expect(staleRes.status).toBe(200);

      // Watermarks must NEVER regress
      const wm2 = await env.DB.prepare("SELECT durable_upto FROM consumer_watermarks WHERE consumer_id = ?").bind(TEST_DEVICE_ID).first<any>();
      expect(wm2?.durable_upto).toBe(5);
      const dc2 = await env.DB.prepare("SELECT last_acked_mutation_seq FROM device_cursors WHERE device_id = ?").bind(TEST_DEVICE_ID).first<any>();
      expect(dc2?.last_acked_mutation_seq).toBe(5);
    });

    it("rejects future confirmed_seq or confirmed_mutation_seq exceeding high-water marks with 400", async () => {
      await env.DB.prepare("UPDATE bridge_metadata SET value = 2 WHERE key = 'last_issued_seq'").run();
      await env.DB.prepare("UPDATE bridge_metadata SET value = 2 WHERE key = 'last_entity_mutation_seq'").run();

      const futureCapRes = await dispatch(new Request("http://localhost/api/v1/sync/confirm", {
        method: "POST",
        headers: AUTH_HEADER,
        body: JSON.stringify({
          consumer_id: TEST_DEVICE_ID,
          confirmed_seq: 99
        })
      }));
      expect(futureCapRes.status).toBe(400);
      const capJson = await futureCapRes.json() as any;
      expect(capJson.error).toBe("future_sequence_rejected");

      const futureMutRes = await dispatch(new Request("http://localhost/api/v1/sync/confirm", {
        method: "POST",
        headers: AUTH_HEADER,
        body: JSON.stringify({
          consumer_id: TEST_DEVICE_ID,
          confirmed_mutation_seq: 99
        })
      }));
      expect(futureMutRes.status).toBe(400);
      const mutJson = await futureMutRes.json() as any;
      expect(mutJson.error).toBe("future_sequence_rejected");
    });

    it("rejects mutation confirmation with non-UUID consumer_id while preserving Phase 6 opaque capture confirmation", async () => {
      // 1a. Non-UUID consumer_id with confirmed_mutation_seq is REJECTED
      const resNonUuidMut = await dispatch(new Request("http://localhost/api/v1/sync/confirm", {
        method: "POST",
        headers: AUTH_HEADER,
        body: JSON.stringify({
          consumer_id: "laptop-main", // Opaque non-UUID string
          confirmed_mutation_seq: 0
        })
      }));
      expect(resNonUuidMut.status).toBe(400);
      expect((await resNonUuidMut.json() as any).error).toBe("invalid_consumer_id");

      // 1b. Non-v4 version nibble with confirmed_mutation_seq is REJECTED
      const resNonV4Mut = await dispatch(new Request("http://localhost/api/v1/sync/confirm", {
        method: "POST",
        headers: AUTH_HEADER,
        body: JSON.stringify({
          consumer_id: "44444444-4444-1444-8444-444444444444", // Version 1, not 4
          confirmed_mutation_seq: 0
        })
      }));
      expect(resNonV4Mut.status).toBe(400);
      expect((await resNonV4Mut.json() as any).error).toBe("invalid_consumer_id");

      // 1c. Invalid variant nibble with confirmed_mutation_seq is REJECTED
      const resNonVariantMut = await dispatch(new Request("http://localhost/api/v1/sync/confirm", {
        method: "POST",
        headers: AUTH_HEADER,
        body: JSON.stringify({
          consumer_id: "44444444-4444-4444-3444-444444444444", // Variant 3, not [89ab]
          confirmed_mutation_seq: 0
        })
      }));
      expect(resNonVariantMut.status).toBe(400);
      expect((await resNonVariantMut.json() as any).error).toBe("invalid_consumer_id");

      // 2. Non-UUID consumer_id with capture-only confirmed_seq is ACCEPTED (Phase 6 backward compatibility)
      const resOpaqueCapture = await dispatch(new Request("http://localhost/api/v1/sync/confirm", {
        method: "POST",
        headers: AUTH_HEADER,
        body: JSON.stringify({
          consumer_id: "laptop-main", // Opaque Phase 6 identifier
          confirmed_seq: 0
        })
      }));
      expect(resOpaqueCapture.status).toBe(200);
      expect((await resOpaqueCapture.json() as any).consumer_id).toBe("laptop-main");

      // 2b. Non-v4 UUID string with capture-only confirmed_seq is also ACCEPTED (opaque string up to 128 chars)
      const resNonV4Capture = await dispatch(new Request("http://localhost/api/v1/sync/confirm", {
        method: "POST",
        headers: AUTH_HEADER,
        body: JSON.stringify({
          consumer_id: "44444444-4444-1444-8444-444444444444", // Valid opaque string for Phase 6
          confirmed_seq: 0
        })
      }));
      expect(resNonV4Capture.status).toBe(200);
      expect((await resNonV4Capture.json() as any).consumer_id).toBe("44444444-4444-1444-8444-444444444444");

      // 3. Missing consumer_id is REJECTED
      const resMissing = await dispatch(new Request("http://localhost/api/v1/sync/confirm", {
        method: "POST",
        headers: AUTH_HEADER,
        body: JSON.stringify({ confirmed_seq: 0 })
      }));
      expect(resMissing.status).toBe(400);
      expect((await resMissing.json() as any).error).toBe("invalid_consumer_id");
    });
  });

  // ==========================================================================
  // Area 5: Canonical JSON Golden Fixtures & Request Validation
  // ==========================================================================
  describe("5. Canonical JSON Determinism & Request Validation", () => {
    it("matches exact cross-platform golden canonical JSON strings and SHA-256 hashes with Rust Stage 7.1", async () => {
      // Fixture 1: Nested object with unordered keys, arrays, booleans, and null
      const fixture1 = {
        d: true,
        b: {
          z: 9,
          a: [3, 2, 1]
        },
        c: null,
        a: "hello"
      };
      const f1Canonical = toCanonicalJson(fixture1);
      expect(f1Canonical).toBe('{"a":"hello","b":{"a":[3,2,1],"z":9},"c":null,"d":true}');
      const f1Hash = await computeSha256(f1Canonical);
      expect(f1Hash).toBe("6d14d63f6ddae530751a702e2e6745ed01083c6fa16b597be7b20767cd926701");

      // Fixture 2: Unicode and escaped control characters
      const fixture2 = {
        unicode: "日本語 & हिन्दी & 🦀",
        text: "Line1\nLine2\t\"Quotes\" & \\Backslash\\",
        symbols: "<>&'\""
      };
      const f2Canonical = toCanonicalJson(fixture2);
      expect(f2Canonical).toBe('{"symbols":"<>&\'\\"","text":"Line1\\nLine2\\t\\"Quotes\\" & \\\\Backslash\\\\","unicode":"日本語 & हिन्दी & 🦀"}');
      const f2Hash = await computeSha256(f2Canonical);
      expect(f2Hash).toBe("14280e19ef80f5e653a4a3e6e959a7d004a2c5825e1e04d267bcf15708028ba8");

      // Fixture 3: Numerical values (integers, negative numbers, floats, zero)
      const fixture3 = {
        int: 100,
        float: 3.14159,
        neg: -50,
        zero: 0
      };
      const f3Canonical = toCanonicalJson(fixture3);
      expect(f3Canonical).toBe('{"float":3.14159,"int":100,"neg":-50,"zero":0}');
      const f3Hash = await computeSha256(f3Canonical);
      expect(f3Hash).toBe("b9bd9ca8daf2d92278a067e2145ffa561a2aa0dd9dafb8d0d138ce154934526a");
    });

    it("rejects unauthenticated push with 401 Unauthorized", async () => {
      const res = await dispatch(new Request("http://localhost/api/v1/sync/push", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ device_id: TEST_DEVICE_ID, mutations: [] })
      }));
      expect(res.status).toBe(401);
      const json = await res.json() as any;
      expect(json).toEqual({ error: "unauthorized" });
    });

    it("rejects malformed JSON body with 400 invalid_json_payload", async () => {
      const res = await dispatch(new Request("http://localhost/api/v1/sync/push", {
        method: "POST",
        headers: AUTH_HEADER,
        body: "invalid-not-json{"
      }));
      expect(res.status).toBe(400);
      const json = await res.json() as any;
      expect(json).toEqual({ error: "invalid_json_payload" });
    });

    it("rejects missing, empty, or non-v4 UUID device_id with 400 invalid_device_id", async () => {
      // Blank
      const res1 = await dispatch(new Request("http://localhost/api/v1/sync/push", {
        method: "POST",
        headers: AUTH_HEADER,
        body: JSON.stringify({ device_id: "  ", mutations: [] })
      }));
      expect(res1.status).toBe(400);
      expect((await res1.json() as any).error).toBe("invalid_device_id");

      // Non-UUID string
      const res2 = await dispatch(new Request("http://localhost/api/v1/sync/push", {
        method: "POST",
        headers: AUTH_HEADER,
        body: JSON.stringify({ device_id: "laptop-main", mutations: [] })
      }));
      expect(res2.status).toBe(400);
      expect((await res2.json() as any).error).toBe("invalid_device_id");

      // Non-v4 version nibble (version 1 instead of 4)
      const res3 = await dispatch(new Request("http://localhost/api/v1/sync/push", {
        method: "POST",
        headers: AUTH_HEADER,
        body: JSON.stringify({ device_id: "11111111-1111-1111-8111-111111111111", mutations: [] })
      }));
      expect(res3.status).toBe(400);
      expect((await res3.json() as any).error).toBe("invalid_device_id");

      // Invalid variant nibble (variant 1 instead of [89ab])
      const res4 = await dispatch(new Request("http://localhost/api/v1/sync/push", {
        method: "POST",
        headers: AUTH_HEADER,
        body: JSON.stringify({ device_id: "11111111-1111-4111-1111-111111111111", mutations: [] })
      }));
      expect(res4.status).toBe(400);
      expect((await res4.json() as any).error).toBe("invalid_device_id");

      // Invalid variant nibble (variant c instead of [89ab])
      const res5 = await dispatch(new Request("http://localhost/api/v1/sync/push", {
        method: "POST",
        headers: AUTH_HEADER,
        body: JSON.stringify({ device_id: "11111111-1111-4111-c111-111111111111", mutations: [] })
      }));
      expect(res5.status).toBe(400);
      expect((await res5.json() as any).error).toBe("invalid_device_id");
    });

    it("rejects non-array mutations with 400 invalid_mutations_array", async () => {
      const res = await dispatch(new Request("http://localhost/api/v1/sync/push", {
        method: "POST",
        headers: AUTH_HEADER,
        body: JSON.stringify({ device_id: TEST_DEVICE_ID, mutations: "not-an-array" })
      }));
      expect(res.status).toBe(400);
      expect((await res.json() as any).error).toBe("invalid_mutations_array");
    });

    it("rejects batch exceeding 50 mutations with 400 batch_limit_exceeded", async () => {
      const dummyMutations = Array.from({ length: 51 }, (_, i) => ({
        mutation_id: crypto.randomUUID(),
        entity_type: "website",
        entity_id: `site-${i}`,
        operation: "create",
        base_version: 0,
        version: 1,
        sync_hash: "a".repeat(64),
        payload: {}
      }));

      const res = await dispatch(new Request("http://localhost/api/v1/sync/push", {
        method: "POST",
        headers: AUTH_HEADER,
        body: JSON.stringify({ device_id: TEST_DEVICE_ID, mutations: dummyMutations })
      }));
      expect(res.status).toBe(400);
      expect((await res.json() as any).error).toBe("batch_limit_exceeded");
    });

    it("rejects oversized request body with 413 payload_too_large", async () => {
      const res = await dispatch(new Request("http://localhost/api/v1/sync/push", {
        method: "POST",
        headers: {
          ...AUTH_HEADER,
          "Content-Length": "3000000" // 3MB > 2MB
        },
        body: JSON.stringify({ device_id: TEST_DEVICE_ID, mutations: [] })
      }));
      expect(res.status).toBe(413);
      expect((await res.json() as any).error).toBe("payload_too_large");
    });

    it("rejects unsupported entity types with 400 unsupported_entity_type", async () => {
      const mutation = await createMutationInput({
        entity_type: "vehicle", // invalid type
        entity_id: "v-1",
        operation: "create",
        base_version: 0,
        version: 1,
        payload: { make: "Toyota" }
      });

      const res = await dispatch(new Request("http://localhost/api/v1/sync/push", {
        method: "POST",
        headers: AUTH_HEADER,
        body: JSON.stringify({ device_id: TEST_DEVICE_ID, mutations: [mutation] })
      }));
      expect(res.status).toBe(400);
      expect((await res.json() as any).error).toBe("unsupported_entity_type");
    });

    it("rejects invalid operation names with 400 invalid_operation", async () => {
      const mutation = await createMutationInput({
        entity_type: "website",
        entity_id: "w-1",
        operation: "update",
        base_version: 1,
        version: 2,
        payload: { url: "https://example.com" }
      });
      (mutation as any).operation = "patch";

      const res = await dispatch(new Request("http://localhost/api/v1/sync/push", {
        method: "POST",
        headers: AUTH_HEADER,
        body: JSON.stringify({ device_id: TEST_DEVICE_ID, mutations: [mutation] })
      }));
      expect(res.status).toBe(400);
      expect((await res.json() as any).error).toBe("invalid_operation");
    });

    it("rejects malformed or non-v4 UUID mutation_id with 400 invalid_mutation_id", async () => {
      // 1. Opaque non-UUID string
      const mutation1 = await createMutationInput({
        mutation_id: "not-a-valid-uuid",
        entity_type: "website",
        entity_id: "w-1",
        operation: "create",
        base_version: 0,
        version: 1,
        payload: { url: "https://example.com" }
      });

      const res1 = await dispatch(new Request("http://localhost/api/v1/sync/push", {
        method: "POST",
        headers: AUTH_HEADER,
        body: JSON.stringify({ device_id: TEST_DEVICE_ID, mutations: [mutation1] })
      }));
      expect(res1.status).toBe(400);
      expect((await res1.json() as any).error).toBe("invalid_mutation_id");

      // 2. Non-v4 version nibble (version 1 instead of 4)
      const mutation2 = await createMutationInput({
        mutation_id: "22222222-2222-1222-8222-222222222222",
        entity_type: "website",
        entity_id: "w-1",
        operation: "create",
        base_version: 0,
        version: 1,
        payload: { url: "https://example.com" }
      });

      const res2 = await dispatch(new Request("http://localhost/api/v1/sync/push", {
        method: "POST",
        headers: AUTH_HEADER,
        body: JSON.stringify({ device_id: TEST_DEVICE_ID, mutations: [mutation2] })
      }));
      expect(res2.status).toBe(400);
      expect((await res2.json() as any).error).toBe("invalid_mutation_id");

      // 3. Invalid variant nibble (variant 0 instead of [89ab])
      const mutation3 = await createMutationInput({
        mutation_id: "22222222-2222-4222-0222-222222222222",
        entity_type: "website",
        entity_id: "w-1",
        operation: "create",
        base_version: 0,
        version: 1,
        payload: { url: "https://example.com" }
      });

      const res3 = await dispatch(new Request("http://localhost/api/v1/sync/push", {
        method: "POST",
        headers: AUTH_HEADER,
        body: JSON.stringify({ device_id: TEST_DEVICE_ID, mutations: [mutation3] })
      }));
      expect(res3.status).toBe(400);
      expect((await res3.json() as any).error).toBe("invalid_mutation_id");
    });

    it("rejects invalid create version progression (base_version != 0 or version != 1)", async () => {
      const mutation = await createMutationInput({
        entity_type: "website",
        entity_id: "w-1",
        operation: "create",
        base_version: 1,
        version: 2,
        payload: { url: "https://example.com" }
      });

      const res = await dispatch(new Request("http://localhost/api/v1/sync/push", {
        method: "POST",
        headers: AUTH_HEADER,
        body: JSON.stringify({ device_id: TEST_DEVICE_ID, mutations: [mutation] })
      }));
      expect(res.status).toBe(400);
      expect((await res.json() as any).error).toBe("invalid_version_for_create");
    });

    it("rejects invalid update/delete version progression (version <= base_version)", async () => {
      const mutation = await createMutationInput({
        entity_type: "website",
        entity_id: "w-1",
        operation: "update",
        base_version: 2,
        version: 2, // Must be > base_version!
        payload: { url: "https://example.com" }
      });

      const res = await dispatch(new Request("http://localhost/api/v1/sync/push", {
        method: "POST",
        headers: AUTH_HEADER,
        body: JSON.stringify({ device_id: TEST_DEVICE_ID, mutations: [mutation] })
      }));
      expect(res.status).toBe(400);
      expect((await res.json() as any).error).toBe("invalid_version_progression");
    });

    it("rejects payload hash mismatch with 400 hash_mismatch", async () => {
      const mutation = await createMutationInput({
        entity_type: "website",
        entity_id: "w-1",
        operation: "create",
        base_version: 0,
        version: 1,
        payload: { url: "https://example.com" }
      });
      mutation.sync_hash = "f".repeat(64); // Tampered hash

      const res = await dispatch(new Request("http://localhost/api/v1/sync/push", {
        method: "POST",
        headers: AUTH_HEADER,
        body: JSON.stringify({ device_id: TEST_DEVICE_ID, mutations: [mutation] })
      }));
      expect(res.status).toBe(400);
      expect((await res.json() as any).error).toBe("hash_mismatch");
    });

    it("proves replaying the same mutation UUID with different letter casing cannot create a second mutation or advance version/sequence twice", async () => {
      const entityId = crypto.randomUUID();
      const rawMutationIdLower = "aaaaaaaa-bbbb-4ccc-8ddd-eeeeeeeeeeee";
      const rawMutationIdUpper = "AAAAAAAA-BBBB-4CCC-8DDD-EEEEEEEEEEEE";

      // 1. Initial push with lowercase mutation UUID
      const initialMut = await createMutationInput({
        mutation_id: rawMutationIdLower,
        entity_type: "idea",
        entity_id: entityId,
        operation: "create",
        base_version: 0,
        version: 1,
        payload: { title: "Casing Replay Test" }
      });

      const pushRes1 = await dispatch(new Request("http://localhost/api/v1/sync/push", {
        method: "POST",
        headers: AUTH_HEADER,
        body: JSON.stringify({ device_id: TEST_DEVICE_ID, mutations: [initialMut] })
      }));
      expect(pushRes1.status).toBe(200);
      const pushBody1 = await pushRes1.json() as any;
      expect(pushBody1.status).toBe("success");
      expect(pushBody1.applied_mutation_ids).toEqual([rawMutationIdLower]);
      const initialHeadSeq = pushBody1.server_head_mutation_seq;

      // Verify remote state in D1
      const state1 = await env.DB.prepare(
        "SELECT current_version, last_mutation_seq FROM entity_states WHERE entity_id = ?"
      ).bind(entityId).first<any>();
      expect(state1.current_version).toBe(1);

      const mutCount1 = await env.DB.prepare(
        "SELECT COUNT(*) AS c FROM entity_mutations WHERE entity_id = ?"
      ).bind(entityId).first<any>();
      expect(mutCount1.c).toBe(1);

      // 2. Replay push of the EXACT same mutation, but with UPPERCASE mutation_id
      const replayMut = {
        ...initialMut,
        mutation_id: rawMutationIdUpper
      };

      const pushRes2 = await dispatch(new Request("http://localhost/api/v1/sync/push", {
        method: "POST",
        headers: AUTH_HEADER,
        body: JSON.stringify({ device_id: TEST_DEVICE_ID, mutations: [replayMut] })
      }));
      expect(pushRes2.status).toBe(200);
      const pushBody2 = await pushRes2.json() as any;
      expect(pushBody2.status).toBe("success");
      // Canonical response returns normalized lowercase ID
      expect(pushBody2.applied_mutation_ids).toEqual([rawMutationIdLower]);
      // Server head sequence must NOT advance on replay
      expect(pushBody2.server_head_mutation_seq).toBe(initialHeadSeq);

      // Verify D1 state: version and mutation count remain strictly unchanged
      const state2 = await env.DB.prepare(
        "SELECT current_version, last_mutation_seq FROM entity_states WHERE entity_id = ?"
      ).bind(entityId).first<any>();
      expect(state2.current_version).toBe(1);
      expect(state2.last_mutation_seq).toBe(state1.last_mutation_seq);

      const mutCount2 = await env.DB.prepare(
        "SELECT COUNT(*) AS c FROM entity_mutations WHERE entity_id = ?"
      ).bind(entityId).first<any>();
      expect(mutCount2.c).toBe(1);
    });

    it("proves case-varied representations of one device UUID do not create distinct cursors or break own-mutation filtering/acknowledgement", async () => {
      const deviceIdLower = "00000000-0000-4000-8000-00000000000d";
      const deviceIdUpper = "00000000-0000-4000-8000-00000000000D";
      const entityId = crypto.randomUUID();

      // 1. Push a new mutation using UPPERCASE device_id
      const mut = await createMutationInput({
        entity_type: "project",
        entity_id: entityId,
        operation: "create",
        base_version: 0,
        version: 1,
        payload: { name: "Case Variant Device Project" }
      });

      const pushRes = await dispatch(new Request("http://localhost/api/v1/sync/push", {
        method: "POST",
        headers: AUTH_HEADER,
        body: JSON.stringify({ device_id: deviceIdUpper, mutations: [mut] })
      }));
      expect(pushRes.status).toBe(200);

      // Verify D1 entity_mutations and entity_states stored normalized canonical lowercase device_id
      const storedMut = await env.DB.prepare(
        "SELECT device_id FROM entity_mutations WHERE entity_id = ?"
      ).bind(entityId).first<any>();
      expect(storedMut.device_id).toBe(deviceIdLower);

      const storedState = await env.DB.prepare(
        "SELECT last_device_id FROM entity_states WHERE entity_id = ?"
      ).bind(entityId).first<any>();
      expect(storedState.last_device_id).toBe(deviceIdLower);

      // Verify device_cursors table has only 1 row for this device, stored as canonical lowercase
      const cursorRows = await env.DB.prepare(
        "SELECT device_id, last_acked_mutation_seq FROM device_cursors WHERE LOWER(device_id) = ?"
      ).bind(deviceIdLower).all<any>();
      expect(cursorRows.results.length).toBe(1);
      expect(cursorRows.results[0].device_id).toBe(deviceIdLower);
      expect(cursorRows.results[0].last_acked_mutation_seq).toBe(0);

      // 2. Acknowledge with UPPERCASE device_id in confirm endpoint
      const confirmRes = await dispatch(new Request("http://localhost/api/v1/sync/confirm", {
        method: "POST",
        headers: AUTH_HEADER,
        body: JSON.stringify({
          consumer_id: deviceIdUpper,
          confirmed_mutation_seq: 1
        })
      }));
      expect(confirmRes.status).toBe(200);
      const confirmBody = await confirmRes.json() as any;
      expect(confirmBody.consumer_id).toBe(deviceIdLower);

      // Confirm device_cursors still has exactly 1 row (no second cursor created) and watermark advanced
      const cursorRowsAfter = await env.DB.prepare(
        "SELECT device_id, last_acked_mutation_seq FROM device_cursors WHERE LOWER(device_id) = ?"
      ).bind(deviceIdLower).all<any>();
      expect(cursorRowsAfter.results.length).toBe(1);
      expect(cursorRowsAfter.results[0].device_id).toBe(deviceIdLower);
      expect(cursorRowsAfter.results[0].last_acked_mutation_seq).toBe(1);

      // 3. Pull using UPPERCASE device_id: own-mutation filtering must succeed
      const pullResOwn = await dispatch(new Request(`http://localhost/api/v1/sync/pull?device_id=${deviceIdUpper}&mutations_after=0`, {
        method: "GET",
        headers: AUTH_HEADER
      }));
      expect(pullResOwn.status).toBe(200);
      const pullBodyOwn = await pullResOwn.json() as any;
      // Mutation was created by this device, so uppercase device_id query MUST exclude it!
      const ownMuts = pullBodyOwn.mutations.filter((m: any) => m.entity_id === entityId);
      expect(ownMuts.length).toBe(0);

      // A different device (e.g. TEST_DEVICE_A) pulling DOES see the mutation
      const pullResPeer = await dispatch(new Request(`http://localhost/api/v1/sync/pull?device_id=${TEST_DEVICE_A}&mutations_after=0`, {
        method: "GET",
        headers: AUTH_HEADER
      }));
      expect(pullResPeer.status).toBe(200);
      const pullBodyPeer = await pullResPeer.json() as any;
      const peerMuts = pullBodyPeer.mutations.filter((m: any) => m.entity_id === entityId);
      expect(peerMuts.length).toBe(1);
      expect(peerMuts[0].device_id).toBe(deviceIdLower);
    });

    it("proves whitespace is consistently normalized across push, pull, and confirm endpoints", async () => {
      const cleanDeviceId = "00000000-0000-4000-8000-00000000000e";
      const paddedDeviceId = "  00000000-0000-4000-8000-00000000000e  ";
      const cleanMutationId = "ffffffff-ffff-4fff-bfff-fffffffffffe";
      const paddedMutationId = "  ffffffff-ffff-4fff-bfff-fffffffffffe  ";
      const entityId = crypto.randomUUID();

      // 1. Push with whitespace-padded device_id and mutation_id
      const mut = await createMutationInput({
        mutation_id: paddedMutationId,
        entity_type: "website",
        entity_id: entityId,
        operation: "create",
        base_version: 0,
        version: 1,
        payload: { title: "Padded Whitespace Site", url: "https://whitespace.com" }
      });

      const pushRes = await dispatch(new Request("http://localhost/api/v1/sync/push", {
        method: "POST",
        headers: AUTH_HEADER,
        body: JSON.stringify({ device_id: paddedDeviceId, mutations: [mut] })
      }));
      expect(pushRes.status).toBe(200);
      const pushBody = await pushRes.json() as any;
      // Response returns trimmed, canonical lowercase mutation_id
      expect(pushBody.applied_mutation_ids).toEqual([cleanMutationId]);

      // D1 stores clean trimmed UUIDs without whitespace
      const storedMut = await env.DB.prepare(
        "SELECT mutation_id, device_id FROM entity_mutations WHERE entity_id = ?"
      ).bind(entityId).first<any>();
      expect(storedMut.mutation_id).toBe(cleanMutationId);
      expect(storedMut.device_id).toBe(cleanDeviceId);

      const storedCursor = await env.DB.prepare(
        "SELECT device_id FROM device_cursors WHERE device_id = ?"
      ).bind(cleanDeviceId).first<any>();
      expect(storedCursor).toBeDefined();
      expect(storedCursor.device_id).toBe(cleanDeviceId);

      // 2. Pull with whitespace-padded device_id
      const pullRes = await dispatch(new Request(`http://localhost/api/v1/sync/pull?device_id=${encodeURIComponent(paddedDeviceId)}&mutations_after=0`, {
        method: "GET",
        headers: AUTH_HEADER
      }));
      expect(pullRes.status).toBe(200);
      const pullBody = await pullRes.json() as any;
      const matchingMuts = pullBody.mutations.filter((m: any) => m.entity_id === entityId);
      expect(matchingMuts.length).toBe(0); // Successfully filtered out as own mutation!

      // 3. Confirm entity mutation with whitespace-padded consumer_id
      const confirmMutRes = await dispatch(new Request("http://localhost/api/v1/sync/confirm", {
        method: "POST",
        headers: AUTH_HEADER,
        body: JSON.stringify({
          consumer_id: paddedDeviceId,
          confirmed_mutation_seq: 1
        })
      }));
      expect(confirmMutRes.status).toBe(200);
      const confirmMutBody = await confirmMutRes.json() as any;
      expect(confirmMutBody.consumer_id).toBe(cleanDeviceId);

      // 4. Capture-only confirm with whitespace preserves trimmed Phase 6 opaque string
      const confirmCapRes = await dispatch(new Request("http://localhost/api/v1/sync/confirm", {
        method: "POST",
        headers: AUTH_HEADER,
        body: JSON.stringify({
          consumer_id: "  Laptop-Main-Opaque  ",
          confirmed_seq: 0
        })
      }));
      expect(confirmCapRes.status).toBe(200);
      const confirmCapBody = await confirmCapRes.json() as any;
      // Opaque case preserved, whitespace trimmed
      expect(confirmCapBody.consumer_id).toBe("Laptop-Main-Opaque");
      const wm = await env.DB.prepare(
        "SELECT consumer_id FROM consumer_watermarks WHERE consumer_id = 'Laptop-Main-Opaque'"
      ).first<any>();
      expect(wm).toBeDefined();
      expect(wm.consumer_id).toBe("Laptop-Main-Opaque");
    });

    it("rejects batch containing duplicate mutation_id with different letter casing with 400 duplicate_mutation_id_in_batch", async () => {
      const mutLower = await createMutationInput({
        mutation_id: "55555555-5555-4555-8555-555555555555",
        entity_type: "idea",
        entity_id: crypto.randomUUID(),
        operation: "create",
        base_version: 0,
        version: 1,
        payload: { title: "Idea A" }
      });
      const mutUpper = await createMutationInput({
        mutation_id: "55555555-5555-4555-8555-555555555555".toUpperCase(),
        entity_type: "idea",
        entity_id: crypto.randomUUID(),
        operation: "create",
        base_version: 0,
        version: 1,
        payload: { title: "Idea B" }
      });

      const res = await dispatch(new Request("http://localhost/api/v1/sync/push", {
        method: "POST",
        headers: AUTH_HEADER,
        body: JSON.stringify({ device_id: TEST_DEVICE_ID, mutations: [mutLower, mutUpper] })
      }));
      expect(res.status).toBe(400);
      expect((await res.json() as any).error).toBe("duplicate_mutation_id_in_batch");
    });
  });

  // ==========================================================================
  // Area 6: Push Operations Across All 8 Domain Entity Types
  // ==========================================================================
  describe("6. Push Operations Across All 8 Entity Types", () => {
    const allEntityTypes: Array<{ type: EntityType; payload: Record<string, unknown> }> = [
      { type: "website", payload: { title: "Documentation", url: "https://docs.rs", is_favorite: 1 } },
      { type: "idea", payload: { title: "Sync Engine Idea", description: "Design an outbox engine", priority: "high" } },
      { type: "project", payload: { name: "Personal Hub", description: "Desktop app", status: "in_progress" } },
      { type: "game", payload: { title: "Hollow Knight", platform: "PC", status: "completed" } },
      { type: "movie", payload: { title: "Interstellar", director: "Christopher Nolan", year: 2014 } },
      { type: "series", payload: { title: "Dark", seasons_count: 3, status: "completed" } },
      { type: "anime", payload: { title: "Steins;Gate", episodes_count: 24, status: "completed" } },
      { type: "book", payload: { title: "Designing Data-Intensive Applications", author: "Martin Kleppmann", total_pages: 616 } }
    ];

    for (const { type, payload } of allEntityTypes) {
      it(`supports create, update, and delete lifecycle for '${type}'`, async () => {
        const entityId = crypto.randomUUID();

        // 1. Create
        const createMut = await createMutationInput({
          entity_type: type,
          entity_id: entityId,
          operation: "create",
          base_version: 0,
          version: 1,
          payload
        });

        const pushRes1 = await dispatch(new Request("http://localhost/api/v1/sync/push", {
          method: "POST",
          headers: AUTH_HEADER,
          body: JSON.stringify({ device_id: TEST_DEVICE_ID, mutations: [createMut] })
        }));
        expect(pushRes1.status).toBe(200);
        const body1 = await pushRes1.json() as any;
        expect(body1).toMatchObject({
          status: "success",
          applied_mutation_ids: [createMut.mutation_id]
        });

        const stateRow1 = await env.DB.prepare(
          "SELECT * FROM entity_states WHERE entity_type = ? AND entity_id = ?"
        ).bind(type, entityId).first<any>();
        expect(stateRow1).toBeDefined();
        expect(stateRow1.current_version).toBe(1);
        expect(stateRow1.is_deleted).toBe(0);
        expect(stateRow1.last_device_id).toBe(TEST_DEVICE_ID);
        expect(stateRow1.last_mutation_seq).toBeGreaterThan(0);
        expect(JSON.parse(stateRow1.payload)).toEqual(payload);

        // 2. Update
        const updatedPayload = { ...payload, updated_field: "modified_value" };
        const updateMut = await createMutationInput({
          entity_type: type,
          entity_id: entityId,
          operation: "update",
          base_version: 1,
          version: 2,
          payload: updatedPayload
        });

        const pushRes2 = await dispatch(new Request("http://localhost/api/v1/sync/push", {
          method: "POST",
          headers: AUTH_HEADER,
          body: JSON.stringify({ device_id: TEST_DEVICE_ID, mutations: [updateMut] })
        }));
        expect(pushRes2.status).toBe(200);

        const stateRow2 = await env.DB.prepare(
          "SELECT * FROM entity_states WHERE entity_type = ? AND entity_id = ?"
        ).bind(type, entityId).first<any>();
        expect(stateRow2.current_version).toBe(2);
        expect(stateRow2.is_deleted).toBe(0);
        expect(JSON.parse(stateRow2.payload)).toEqual(updatedPayload);

        // 3. Delete
        const deleteMut = await createMutationInput({
          entity_type: type,
          entity_id: entityId,
          operation: "delete",
          base_version: 2,
          version: 3,
          payload: updatedPayload
        });

        const pushRes3 = await dispatch(new Request("http://localhost/api/v1/sync/push", {
          method: "POST",
          headers: AUTH_HEADER,
          body: JSON.stringify({ device_id: TEST_DEVICE_ID, mutations: [deleteMut] })
        }));
        expect(pushRes3.status).toBe(200);

        const stateRow3 = await env.DB.prepare(
          "SELECT * FROM entity_states WHERE entity_type = ? AND entity_id = ?"
        ).bind(type, entityId).first<any>();
        expect(stateRow3.current_version).toBe(3);
        expect(stateRow3.is_deleted).toBe(1); // Tombstone preserved
      });
    }
  });

  describe("7. Stage 7.4 Accept Remote Resolution Mutation Verification", () => {
    it("active remote entity: resolution mutation with base_version = remote_version, version = MAX + 1, and same canonical payload advances remote state and logs mutation", async () => {
      const entityId = crypto.randomUUID();
      const initialPayload = { id: entityId, title: "Remote State v2", url: "https://remote.org" };

      // 1. Setup server state at current_version = 2
      const m1 = await createMutationInput({
        entity_type: "website",
        entity_id: entityId,
        operation: "create",
        base_version: 0,
        version: 1,
        payload: { id: entityId, title: "Initial v1", url: "https://remote.org" }
      });
      const m2 = await createMutationInput({
        entity_type: "website",
        entity_id: entityId,
        operation: "update",
        base_version: 1,
        version: 2,
        payload: initialPayload
      });

      const pushRes1 = await dispatch(new Request("http://localhost/api/v1/sync/push", {
        method: "POST",
        headers: AUTH_HEADER,
        body: JSON.stringify({ device_id: TEST_DEVICE_ID, mutations: [m1] })
      }));
      expect(pushRes1.status).toBe(200);

      const pushRes2 = await dispatch(new Request("http://localhost/api/v1/sync/push", {
        method: "POST",
        headers: AUTH_HEADER,
        body: JSON.stringify({ device_id: TEST_DEVICE_ID, mutations: [m2] })
      }));
      expect(pushRes2.status).toBe(200);

      const stateBefore = await env.DB.prepare(
        "SELECT current_version, last_mutation_seq, sync_hash FROM entity_states WHERE entity_id = ?"
      ).bind(entityId).first<any>();
      expect(stateBefore.current_version).toBe(2);

      const mutCountBefore = await env.DB.prepare(
        "SELECT COUNT(*) AS c FROM entity_mutations WHERE entity_id = ?"
      ).bind(entityId).first<any>();
      expect(mutCountBefore.c).toBe(2);

      // 2. Client resolves Accept Remote with:
      // - base_version = 2 (remote_version)
      // - version = MAX(local_version=3, remote_version=2) + 1 = 4
      // - same canonical payload and sync_hash as remote state
      const resolutionMut = await createMutationInput({
        entity_type: "website",
        entity_id: entityId,
        operation: "update",
        base_version: 2,
        version: 4,
        payload: initialPayload
      });

      const resMutRes = await dispatch(new Request("http://localhost/api/v1/sync/push", {
        method: "POST",
        headers: AUTH_HEADER,
        body: JSON.stringify({ device_id: TEST_DEVICE_B, mutations: [resolutionMut] })
      }));

      expect(resMutRes.status).toBe(200);
      const resMutBody = await resMutRes.json() as any;
      expect(resMutBody.status).toBe("success");
      expect(resMutBody.applied_mutation_ids).toContain(resolutionMut.mutation_id);

      // 3. Verify D1 entity_states advanced to version 4 and last_device_id updated
      const stateAfter = await env.DB.prepare(
        "SELECT current_version, last_mutation_seq, last_device_id, sync_hash, is_deleted FROM entity_states WHERE entity_id = ?"
      ).bind(entityId).first<any>();
      expect(stateAfter.current_version).toBe(4);
      expect(stateAfter.last_device_id).toBe(TEST_DEVICE_B);
      expect(stateAfter.sync_hash).toBe(resolutionMut.sync_hash);
      expect(stateAfter.is_deleted).toBe(0);
      expect(stateAfter.last_mutation_seq).toBeGreaterThan(stateBefore.last_mutation_seq);

      // 4. Verify entity_mutations logged the new resolution mutation
      const mutAfter = await env.DB.prepare(
        "SELECT mutation_id, base_version, version, device_id FROM entity_mutations WHERE mutation_id = ?"
      ).bind(resolutionMut.mutation_id).first<any>();
      expect(mutAfter).toBeDefined();
      expect(mutAfter.base_version).toBe(2);
      expect(mutAfter.version).toBe(4);
      expect(mutAfter.device_id).toBe(TEST_DEVICE_B);

      const mutCountAfter = await env.DB.prepare(
        "SELECT COUNT(*) AS c FROM entity_mutations WHERE entity_id = ?"
      ).bind(entityId).first<any>();
      expect(mutCountAfter.c).toBe(3);
    });

    it("remote tombstone: verify Accept Remote delete mutation against already-tombstoned remote state", async () => {
      const entityId = crypto.randomUUID();

      // 1. Setup server state at current_version = 2, is_deleted = 1
      const m1 = await createMutationInput({
        entity_type: "website",
        entity_id: entityId,
        operation: "create",
        base_version: 0,
        version: 1,
        payload: { id: entityId, title: "Initial Site", url: "https://tomb.org" }
      });
      const m2 = await createMutationInput({
        entity_type: "website",
        entity_id: entityId,
        operation: "delete",
        base_version: 1,
        version: 2,
        payload: {}
      });

      const pushRes1 = await dispatch(new Request("http://localhost/api/v1/sync/push", {
        method: "POST",
        headers: AUTH_HEADER,
        body: JSON.stringify({ device_id: TEST_DEVICE_ID, mutations: [m1] })
      }));
      expect(pushRes1.status).toBe(200);

      const pushRes2 = await dispatch(new Request("http://localhost/api/v1/sync/push", {
        method: "POST",
        headers: AUTH_HEADER,
        body: JSON.stringify({ device_id: TEST_DEVICE_ID, mutations: [m2] })
      }));
      expect(pushRes2.status).toBe(200);

      const stateBefore = await env.DB.prepare(
        "SELECT current_version, is_deleted, last_mutation_seq FROM entity_states WHERE entity_id = ?"
      ).bind(entityId).first<any>();
      expect(stateBefore.current_version).toBe(2);
      expect(stateBefore.is_deleted).toBe(1);

      // 2. Client resolves Accept Remote against remote tombstone:
      // - base_version = 2 (remote_version)
      // - version = MAX(local_version=2, remote_version=2) + 1 = 3
      // - operation = "delete"
      // - payload = {}
      const deleteResolutionMut = await createMutationInput({
        entity_type: "website",
        entity_id: entityId,
        operation: "delete",
        base_version: 2,
        version: 3,
        payload: {}
      });

      const resDelRes = await dispatch(new Request("http://localhost/api/v1/sync/push", {
        method: "POST",
        headers: AUTH_HEADER,
        body: JSON.stringify({ device_id: TEST_DEVICE_B, mutations: [deleteResolutionMut] })
      }));

      expect(resDelRes.status).toBe(200);
      const resDelBody = await resDelRes.json() as any;
      expect(resDelBody.status).toBe("success");
      expect(resDelBody.applied_mutation_ids).toContain(deleteResolutionMut.mutation_id);

      // 3. Verify D1 entity_states advanced to version 3 and is_deleted remains 1
      const stateAfter = await env.DB.prepare(
        "SELECT current_version, is_deleted, last_device_id, last_mutation_seq FROM entity_states WHERE entity_id = ?"
      ).bind(entityId).first<any>();
      expect(stateAfter.current_version).toBe(3);
      expect(stateAfter.is_deleted).toBe(1);
      expect(stateAfter.last_device_id).toBe(TEST_DEVICE_B);
      expect(stateAfter.last_mutation_seq).toBeGreaterThan(stateBefore.last_mutation_seq);

      // 4. Verify entity_mutations logged the delete mutation
      const mutRow = await env.DB.prepare(
        "SELECT mutation_id, operation, base_version, version FROM entity_mutations WHERE mutation_id = ?"
      ).bind(deleteResolutionMut.mutation_id).first<any>();
      expect(mutRow).toBeDefined();
      expect(mutRow.operation).toBe("delete");
      expect(mutRow.base_version).toBe(2);
      expect(mutRow.version).toBe(3);
    });
  });
});
