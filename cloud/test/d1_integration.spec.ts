import { env } from "cloudflare:test";
import { describe, it, expect, beforeEach, beforeAll } from "vitest";
import { initDatabase, clearDatabase, dispatch } from "./helper";

describe("Cloudflare D1 Integration Test Suite (D1-01 through D1-12)", () => {
  beforeAll(async () => {
    await initDatabase();
  });

  beforeEach(async () => {
    await clearDatabase();
  });

  // Helper to send telegram webhook
  function telegramWebhookReq(updateId: number, text: string = "hello world") {
    return new Request("http://localhost/webhooks/telegram", {
      method: "POST",
      headers: {
        "Content-Type": "application/json",
        "X-Telegram-Bot-Api-Secret-Token": "test-webhook-secret"
      },
      body: JSON.stringify({
        update_id: updateId,
        message: {
          message_id: 100 + updateId,
          from: { id: 123456789 },
          chat: { id: 123456789, type: "private" },
          date: Math.floor(Date.now() / 1000),
          text
        }
      })
    });
  }

  // Helper to send sync confirm
  function syncConfirmReq(consumerId: string, confirmedSeq: number) {
    return new Request("http://localhost/api/v1/sync/confirm", {
      method: "POST",
      headers: {
        "Content-Type": "application/json",
        "Authorization": "Bearer test-sync-bearer-token"
      },
      body: JSON.stringify({
        consumer_id: consumerId,
        confirmed_seq: confirmedSeq
      })
    });
  }

  // Helper to send sync pull
  function syncPullReq(after: number = 0, limit: number = 50) {
    return new Request(`http://localhost/api/v1/sync/pull?after=${after}&limit=${limit}`, {
      method: "GET",
      headers: {
        "Authorization": "Bearer test-sync-bearer-token",
        "X-Consumer-Id": "laptop-main"
      }
    });
  }

  // D1-01: Batch Atomicity & Full Rollback
  it("D1-01: Batch Atomicity & Full Rollback", async () => {
    const now = Math.floor(Date.now() / 1000);
    let batchFailed = false;

    try {
      await env.DB.batch([
        // Valid insert
        env.DB.prepare(
          "INSERT INTO captures (source, external_id, payload, received_at) VALUES (?, ?, ?, ?)"
        ).bind("telegram", "valid-1", "{}", now),
        // Invalid insert: violates CHECK constraint on source
        env.DB.prepare(
          "INSERT INTO captures (source, external_id, payload, received_at) VALUES (?, ?, ?, ?)"
        ).bind("invalid_source_name", "valid-2", "{}", now)
      ]);
    } catch {
      batchFailed = true;
    }

    expect(batchFailed).toBe(true);

    // Verify statement 1 rolled back completely: zero rows in captures
    const countRow = await env.DB.prepare("SELECT COUNT(*) AS total FROM captures").first();
    expect(countRow?.total).toBe(0);
  });

  // D1-02: Duplicate Ingress Idempotency
  it("D1-02: Duplicate Ingress Idempotency", async () => {
    const req1 = telegramWebhookReq(10001, "First submission");
    const res1 = await dispatch(req1);
    expect(res1.status).toBe(200);
    const body1 = await res1.json();
    expect(body1).toMatchObject({ status: "captured", external_id: "10001" });

    // Second call with identical update_id
    const req2 = telegramWebhookReq(10001, "First submission retry");
    const res2 = await dispatch(req2);
    expect(res2.status).toBe(200);
    const body2 = await res2.json();
    expect(body2).toMatchObject({ status: "already_received", external_id: "10001" });

    // Verify exactly one capture row exists
    const countRow = await env.DB.prepare(
      "SELECT COUNT(*) AS total FROM captures WHERE external_id = '10001'"
    ).first();
    expect(countRow?.total).toBe(1);
  });

  // D1-03: Repeated Confirmation Idempotency
  it("D1-03: Repeated Confirmation Idempotency", async () => {
    // Ingest 3 captures
    for (let i = 1; i <= 3; i++) {
      const res = await dispatch(telegramWebhookReq(20000 + i, `Capture ${i}`));
      expect(res.status).toBe(200);
    }

    // Repeated confirmations for sequence 3
    for (let i = 0; i < 3; i++) {
      const confirmRes = await dispatch(syncConfirmReq("laptop-main", 3));
      expect(confirmRes.status).toBe(200);
      const confirmBody = await confirmRes.json();
      expect(confirmBody).toMatchObject({
        consumer_id: "laptop-main",
        confirmed_seq: 3,
        status: "confirmed"
      });
    }

    const watermarkRow = await env.DB.prepare(
      "SELECT durable_upto FROM consumer_watermarks WHERE consumer_id = 'laptop-main'"
    ).first();
    expect(watermarkRow?.durable_upto).toBe(3);
  });

  // D1-04: Stale Confirmation Non-Regression
  it("D1-04: Stale Confirmation Non-Regression", async () => {
    // Ingest 5 captures
    for (let i = 1; i <= 5; i++) {
      await dispatch(telegramWebhookReq(30000 + i, `Capture ${i}`));
    }

    // Confirm sequence 5
    const res1 = await dispatch(syncConfirmReq("laptop-main", 5));
    expect(res1.status).toBe(200);

    const watermark1 = await env.DB.prepare(
      "SELECT durable_upto FROM consumer_watermarks WHERE consumer_id = 'laptop-main'"
    ).first();
    expect(watermark1?.durable_upto).toBe(5);

    // Stale confirmation arriving late with sequence 3
    const res2 = await dispatch(syncConfirmReq("laptop-main", 3));
    expect(res2.status).toBe(200);

    // Watermark must remain at 5 (MAX guard prevents regression)
    const watermark2 = await env.DB.prepare(
      "SELECT durable_upto FROM consumer_watermarks WHERE consumer_id = 'laptop-main'"
    ).first();
    expect(watermark2?.durable_upto).toBe(5);
  });

  // D1-05: Invalid Future Sequence Rejection
  it("D1-05: Invalid Future Sequence Rejection", async () => {
    // Ingest 3 captures (head_seq = 3)
    for (let i = 1; i <= 3; i++) {
      await dispatch(telegramWebhookReq(40000 + i, `Capture ${i}`));
    }

    // Attempt to confirm sequence 999 (unallocated future sequence)
    const res = await dispatch(syncConfirmReq("laptop-main", 999));
    expect(res.status).toBe(400);
    const body = await res.json();
    expect(body).toMatchObject({ error: "future_sequence_rejected" });

    // Verify consumer_watermarks has not recorded 999
    const watermarkRow = await env.DB.prepare(
      "SELECT durable_upto FROM consumer_watermarks WHERE consumer_id = 'laptop-main'"
    ).first();
    expect(watermarkRow?.durable_upto ?? 0).toBe(0);
  });

  // D1-06: AUTOINCREMENT Monotonicity
  it("D1-06: AUTOINCREMENT Monotonicity", async () => {
    // Insert 5 captures (seq 1..5)
    for (let i = 1; i <= 5; i++) {
      await dispatch(telegramWebhookReq(50000 + i, `Capture ${i}`));
    }

    // Ingest 6th capture (allocates seq 6) and delete it (simulating deletion/pruning)
    await dispatch(telegramWebhookReq(50006, "Capture 6"));
    await env.DB.prepare("DELETE FROM captures WHERE external_id = '50006'").run();

    // Ingest 7th capture
    await dispatch(telegramWebhookReq(50007, "Capture 7"));

    const capture7 = await env.DB.prepare(
      "SELECT seq FROM captures WHERE external_id = '50007'"
    ).first();

    // Sequence must be >= 7 (sequence 6 was consumed and is never reused despite deletion)
    expect(capture7 && typeof capture7.seq === "number").toBe(true);
    expect(capture7!.seq as number).toBeGreaterThanOrEqual(7);
  });

  // D1-07: Concurrent Ingestion & Confirmation
  it("D1-07: Concurrent Ingestion & Confirmation", async () => {
    // Run 10 parallel webhook requests simultaneously with 2 confirmations
    const webhookPromises = Array.from({ length: 10 }, (_, i) =>
      dispatch(telegramWebhookReq(60000 + i, `Concurrent Msg ${i}`))
    );

    const confirmPromises = [
      dispatch(syncConfirmReq("laptop-main", 1)),
      dispatch(syncConfirmReq("laptop-main", 2))
    ];

    const results = await Promise.all([...webhookPromises, ...confirmPromises]);

    // All webhooks must succeed (status 200)
    for (let i = 0; i < 10; i++) {
      expect(results[i].status).toBe(200);
    }

    // Both confirmations must complete with valid status (200 or 400 depending on race timing)
    expect([200, 400]).toContain(results[10].status);
    expect([200, 400]).toContain(results[11].status);

    const totalCaptures = await env.DB.prepare("SELECT COUNT(*) AS total FROM captures").first();
    expect(totalCaptures?.total).toBe(10);
  });

  // D1-08: 7-Day Retention Pruning
  it("D1-08: 7-Day Retention Pruning", async () => {
    const now = Math.floor(Date.now() / 1000);
    const eightDaysAgo = now - (8 * 86400);
    const threeDaysAgo = now - (3 * 86400);

    // Insert capture 1: confirmed 8 days ago
    await env.DB.prepare(
      "INSERT INTO captures (seq, source, external_id, payload, received_at, confirmed_at) VALUES (?, ?, ?, ?, ?, ?)"
    ).bind(1, "telegram", "old-confirmed-8d", "{}", eightDaysAgo, eightDaysAgo).run();

    // Insert capture 2: confirmed 3 days ago
    await env.DB.prepare(
      "INSERT INTO captures (seq, source, external_id, payload, received_at, confirmed_at) VALUES (?, ?, ?, ?, ?, ?)"
    ).bind(2, "telegram", "recent-confirmed-3d", "{}", threeDaysAgo, threeDaysAgo).run();

    // Set bridge_metadata head_seq = 2
    await env.DB.prepare(
      "UPDATE bridge_metadata SET value = 2, updated_at = ? WHERE key = 'last_issued_seq'"
    ).bind(now).run();

    // Run confirmation batch (prunes confirmed <= 7 days ago)
    const res = await dispatch(syncConfirmReq("laptop-main", 2));
    expect(res.status).toBe(200);

    // Capture 1 (8 days ago) must be pruned
    const row1 = await env.DB.prepare(
      "SELECT 1 FROM captures WHERE external_id = 'old-confirmed-8d'"
    ).first();
    expect(row1).toBeNull();

    // Capture 2 (3 days ago) must be preserved
    const row2 = await env.DB.prepare(
      "SELECT 1 FROM captures WHERE external_id = 'recent-confirmed-3d'"
    ).first();
    expect(row2).not.toBeNull();
  });

  // D1-09: Pending Captures Preserved
  it("D1-09: Pending Captures Preserved", async () => {
    const now = Math.floor(Date.now() / 1000);
    const thirtyDaysAgo = now - (30 * 86400);

    // Insert capture pending confirmation (received 30 days ago, confirmed_at = NULL)
    await env.DB.prepare(
      "INSERT INTO captures (seq, source, external_id, payload, received_at, confirmed_at) VALUES (?, ?, ?, ?, ?, NULL)"
    ).bind(10, "telegram", "pending-30d", "{}", thirtyDaysAgo).run();

    // Update high-water mark
    await env.DB.prepare(
      "UPDATE bridge_metadata SET value = 10, updated_at = ? WHERE key = 'last_issued_seq'"
    ).bind(now).run();

    // Run confirmation batch
    const res = await dispatch(syncConfirmReq("laptop-main", 5));
    expect(res.status).toBe(200);

    // Pending capture must NEVER be pruned because confirmed_at is NULL
    const row = await env.DB.prepare(
      "SELECT 1 FROM captures WHERE external_id = 'pending-30d'"
    ).first();
    expect(row).not.toBeNull();
  });

  // D1-10: Late Duplicate Ingress After Cleanup
  it("D1-10: Late Duplicate Ingress After Cleanup", async () => {
    const updateId = 88888;

    // 1. Ingest capture
    const res1 = await dispatch(telegramWebhookReq(updateId, "Original text"));
    expect(res1.status).toBe(200);

    // 2. Simulate 7-day retention cleanup by deleting the captures row,
    //    while preserving source_dedup_log entry
    await env.DB.prepare("DELETE FROM captures WHERE external_id = '88888'").run();

    const dedupExists = await env.DB.prepare(
      "SELECT 1 FROM source_dedup_log WHERE source = 'telegram' AND external_id = '88888'"
    ).first();
    expect(dedupExists).not.toBeNull();

    // 3. Resubmit same Telegram update_id
    const res2 = await dispatch(telegramWebhookReq(updateId, "Replay text"));
    expect(res2.status).toBe(200);
    const body2 = await res2.json();
    expect(body2).toMatchObject({ status: "already_received", external_id: "88888" });

    // 4. Assert 0 new rows were created in captures
    const captureCount = await env.DB.prepare(
      "SELECT COUNT(*) AS total FROM captures WHERE external_id = '88888'"
    ).first();
    expect(captureCount?.total).toBe(0);
  });

  // D1-11: Laptop Crash Recovery Simulation
  it("D1-11: Laptop Crash Recovery Simulation", async () => {
    // Ingest captures 1..5
    for (let i = 1; i <= 5; i++) {
      await dispatch(telegramWebhookReq(70000 + i, `Page 1 Item ${i}`));
    }

    // Laptop pulls page 1 (after=0, limit=5)
    const pull1Res = await dispatch(syncPullReq(0, 5));
    expect(pull1Res.status).toBe(200);
    const pull1Body = await pull1Res.json() as any;
    expect(pull1Body.captures.length).toBe(5);
    expect(pull1Body.captures[0].seq).toBe(1);
    expect(pull1Body.captures[4].seq).toBe(5);

    // Laptop commits locally through seq 5, but crashes before sending confirmation.
    // On restart, laptop knows last_local_durable_seq = 5 and confirms seq 5:
    const confirmRes = await dispatch(syncConfirmReq("laptop-main", 5));
    expect(confirmRes.status).toBe(200);

    // Meanwhile, new captures arrive on cloud
    for (let i = 6; i <= 8; i++) {
      await dispatch(telegramWebhookReq(70000 + i, `Page 2 Item ${i}`));
    }

    // Laptop pulls after=5
    const pull2Res = await dispatch(syncPullReq(5, 5));
    expect(pull2Res.status).toBe(200);
    const pull2Body = await pull2Res.json() as any;
    expect(pull2Body.captures.length).toBe(3);
    expect(pull2Body.captures[0].seq).toBe(6);
    expect(pull2Body.captures[2].seq).toBe(8);

    // Zero duplicate captures were redelivered
    expect(pull2Body.captures.some((c: any) => c.seq <= 5)).toBe(false);
  });

  // D1-12: Post-Pruning Repeated Confirmation & Durable High-Water Mark Validation
  it("D1-12: Post-Pruning Repeated Confirmation & Durable High-Water Mark Validation", async () => {
    // 1. Ingest captures through sequence 150
    // Fast batch insertion of 150 captures to simulate historical ingestion
    const now = Math.floor(Date.now() / 1000);
    for (let batchStart = 1; batchStart <= 150; batchStart += 50) {
      const batchStmts = [];
      for (let i = batchStart; i < batchStart + 50; i++) {
        batchStmts.push(
          env.DB.prepare(
            "INSERT INTO captures (seq, source, external_id, payload, received_at) VALUES (?, ?, ?, ?, ?)"
          ).bind(i, "telegram", `historical-${i}`, "{}", now)
        );
      }
      await env.DB.batch(batchStmts);
    }

    // Verify trigger advanced bridge_metadata.last_issued_seq to 150
    const headRow = await env.DB.prepare(
      "SELECT value FROM bridge_metadata WHERE key = 'last_issued_seq'"
    ).first();
    expect(headRow?.value).toBe(150);

    // 2. Confirm sequence 150
    const confirmRes1 = await dispatch(syncConfirmReq("laptop-main", 150));
    expect(confirmRes1.status).toBe(200);

    const watermarkRow1 = await env.DB.prepare(
      "SELECT durable_upto FROM consumer_watermarks WHERE consumer_id = 'laptop-main'"
    ).first();
    expect(watermarkRow1?.durable_upto).toBe(150);

    // 3. Delete all capture rows 1..150 from captures (simulating 7-day retention cleanup)
    await env.DB.prepare("DELETE FROM captures").run();

    const remainingCaptures = await env.DB.prepare("SELECT COUNT(*) AS total FROM captures").first();
    expect(remainingCaptures?.total).toBe(0);

    // bridge_metadata.last_issued_seq must still be 150
    const headAfterPrune = await env.DB.prepare(
      "SELECT value FROM bridge_metadata WHERE key = 'last_issued_seq'"
    ).first();
    expect(headAfterPrune?.value).toBe(150);

    // 4. Retry confirmation for sequence 150
    // Must succeed because validation queries bridge_metadata (150) rather than prunable captures (0)
    const retryRes = await dispatch(syncConfirmReq("laptop-main", 150));
    expect(retryRes.status).toBe(200);
    const retryBody = await retryRes.json();
    expect(retryBody).toMatchObject({
      consumer_id: "laptop-main",
      confirmed_seq: 150,
      status: "confirmed"
    });

    const watermarkRow2 = await env.DB.prepare(
      "SELECT durable_upto FROM consumer_watermarks WHERE consumer_id = 'laptop-main'"
    ).first();
    expect(watermarkRow2?.durable_upto).toBe(150);

    // 5. Attempt confirmation with future sequence 151
    const futureRes = await dispatch(syncConfirmReq("laptop-main", 151));
    expect(futureRes.status).toBe(400);
    const futureBody = await futureRes.json();
    expect(futureBody).toMatchObject({ error: "future_sequence_rejected" });
  });
});
