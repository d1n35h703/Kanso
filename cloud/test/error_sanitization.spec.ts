import { env } from "cloudflare:test";
import { describe, it, expect, beforeEach, beforeAll } from "vitest";
import worker from "../src/index";
import { Env } from "../src/types";
import { initDatabase, clearDatabase } from "./helper";

const SENSITIVE_LEAK_MARKERS = [
  "captures_internal_secret_schema",
  "leak_test_col_secret_token",
  "D1_ERROR: SQLiteVirtualMachine.execute (file:///cloud/db/d1_v8_isolate.cpp:42)",
  "SELECT seq, source, external_id, payload FROM secret_captures_table",
  "FATAL_D1_INTERNAL_CORRUPTION: transaction 0xDEADBEEF"
];

function createFaultyEnv(sensitiveMessage: string): Env {
  const faultyDb: D1Database = {
    prepare: (_query: string) => {
      throw new Error(sensitiveMessage);
    },
    batch: async (_statements: unknown[]) => {
      throw new Error(sensitiveMessage);
    },
    dump: async () => {
      throw new Error(sensitiveMessage);
    },
    exec: async (_query: string) => {
      throw new Error(sensitiveMessage);
    },
    withSession: (_token?: string) => {
      throw new Error(sensitiveMessage);
    }
  };

  return {
    DB: faultyDb,
    TELEGRAM_WEBHOOK_SECRET: env.TELEGRAM_WEBHOOK_SECRET || "test-webhook-secret",
    TELEGRAM_OWNER_ID: env.TELEGRAM_OWNER_ID || "123456789",
    SYNC_BEARER_TOKEN: env.SYNC_BEARER_TOKEN || "test-sync-bearer-token"
  };
}

describe("P1 Security Remediation: Error Response Sanitization", () => {
  beforeAll(async () => {
    await initDatabase();
  });

  beforeEach(async () => {
    await clearDatabase();
  });

  it("Telegram Webhook internal database failure returns generic 503 without leaking diagnostics", async () => {
    const sensitiveMsg = `D1_ERROR: table '${SENSITIVE_LEAK_MARKERS[0]}' failed on column '${SENSITIVE_LEAK_MARKERS[1]}' at ${SENSITIVE_LEAK_MARKERS[2]}`;
    const faultyEnv = createFaultyEnv(sensitiveMsg);

    const req = new Request("http://localhost/webhooks/telegram", {
      method: "POST",
      headers: {
        "Content-Type": "application/json",
        "X-Telegram-Bot-Api-Secret-Token": "test-webhook-secret"
      },
      body: JSON.stringify({
        update_id: 99001,
        message: {
          message_id: 99001,
          from: { id: 123456789 },
          chat: { id: 123456789, type: "private" },
          date: Math.floor(Date.now() / 1000),
          text: "Sensitive error trigger test"
        }
      })
    });

    const res = await worker.fetch(req, faultyEnv);
    expect(res.status).toBe(503);
    expect(res.headers.get("Content-Type")).toBe("application/json");

    // Verify all headers are clean of sensitive diagnostic strings
    for (const [headerKey, headerVal] of res.headers.entries()) {
      for (const marker of SENSITIVE_LEAK_MARKERS) {
        expect(headerKey).not.toContain(marker);
        expect(headerVal).not.toContain(marker);
      }
    }

    const rawText = await res.text();
    const body = JSON.parse(rawText);

    // Assert exact safe client-facing structure
    expect(body).toEqual({
      error: "persistence_failed",
      message: "An internal error occurred while persisting capture."
    });

    // Assert sensitive strings are strictly absent
    expect(body.details).toBeUndefined();
    for (const marker of SENSITIVE_LEAK_MARKERS) {
      expect(rawText).not.toContain(marker);
    }
  });

  it("Generic Capture internal failure returns generic 503 without leaking diagnostics", async () => {
    const sensitiveMsg = `D1_ERROR: query '${SENSITIVE_LEAK_MARKERS[3]}' failed at ${SENSITIVE_LEAK_MARKERS[4]}`;
    const faultyEnv = createFaultyEnv(sensitiveMsg);

    const req = new Request("http://localhost/api/v1/captures", {
      method: "POST",
      headers: {
        "Content-Type": "application/json",
        "Authorization": "Bearer test-sync-bearer-token"
      },
      body: JSON.stringify({
        source: "cli",
        external_id: "test-cli-leak-1",
        payload: { raw_text: "test" }
      })
    });

    const res = await worker.fetch(req, faultyEnv);
    expect(res.status).toBe(503);

    const rawText = await res.text();
    const body = JSON.parse(rawText);

    expect(body).toEqual({
      error: "persistence_failed",
      message: "An internal error occurred while persisting capture."
    });
    expect(body.details).toBeUndefined();

    for (const marker of SENSITIVE_LEAK_MARKERS) {
      expect(rawText).not.toContain(marker);
    }
  });

  it("Sync Pull internal database failure returns generic 500 without leaking diagnostics", async () => {
    const sensitiveMsg = `D1_ERROR: table '${SENSITIVE_LEAK_MARKERS[0]}' is corrupted at ${SENSITIVE_LEAK_MARKERS[2]}`;
    const faultyEnv = createFaultyEnv(sensitiveMsg);

    const req = new Request("http://localhost/api/v1/sync/pull?after=0&limit=50", {
      method: "GET",
      headers: {
        "Authorization": "Bearer test-sync-bearer-token"
      }
    });

    const res = await worker.fetch(req, faultyEnv);
    expect(res.status).toBe(500);
    expect(res.headers.get("Content-Type")).toBe("application/json");

    for (const [headerKey, headerVal] of res.headers.entries()) {
      for (const marker of SENSITIVE_LEAK_MARKERS) {
        expect(headerKey).not.toContain(marker);
        expect(headerVal).not.toContain(marker);
      }
    }

    const rawText = await res.text();
    const body = JSON.parse(rawText);

    expect(body).toEqual({
      error: "pull_failed",
      message: "An internal error occurred while retrieving captures."
    });
    expect(body.details).toBeUndefined();

    for (const marker of SENSITIVE_LEAK_MARKERS) {
      expect(rawText).not.toContain(marker);
    }
  });

  it("Sync Confirm internal database failure returns generic 500 without leaking diagnostics", async () => {
    const sensitiveMsg = `D1_ERROR: query '${SENSITIVE_LEAK_MARKERS[3]}' failed on lock '${SENSITIVE_LEAK_MARKERS[4]}'`;
    const faultyEnv = createFaultyEnv(sensitiveMsg);

    const req = new Request("http://localhost/api/v1/sync/confirm", {
      method: "POST",
      headers: {
        "Content-Type": "application/json",
        "Authorization": "Bearer test-sync-bearer-token"
      },
      body: JSON.stringify({
        consumer_id: "laptop-main",
        confirmed_seq: 1
      })
    });

    const res = await worker.fetch(req, faultyEnv);
    expect(res.status).toBe(500);
    expect(res.headers.get("Content-Type")).toBe("application/json");

    for (const [headerKey, headerVal] of res.headers.entries()) {
      for (const marker of SENSITIVE_LEAK_MARKERS) {
        expect(headerKey).not.toContain(marker);
        expect(headerVal).not.toContain(marker);
      }
    }

    const rawText = await res.text();
    const body = JSON.parse(rawText);

    expect(body).toEqual({
      error: "confirmation_failed",
      message: "An internal error occurred while confirming captures."
    });
    expect(body.details).toBeUndefined();

    for (const marker of SENSITIVE_LEAK_MARKERS) {
      expect(rawText).not.toContain(marker);
    }
  });

  it("Preserves existing authentication and validation behavior", async () => {
    // 1. Unauthenticated webhook
    const unauthWebhook = await worker.fetch(new Request("http://localhost/webhooks/telegram", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ update_id: 1 })
    }), env);
    expect(unauthWebhook.status).toBe(401);
    expect(await unauthWebhook.json()).toEqual({ error: "unauthorized_webhook_secret" });

    // 2. Unauthorized sender
    const forbiddenWebhook = await worker.fetch(new Request("http://localhost/webhooks/telegram", {
      method: "POST",
      headers: {
        "Content-Type": "application/json",
        "X-Telegram-Bot-Api-Secret-Token": "test-webhook-secret"
      },
      body: JSON.stringify({
        update_id: 2,
        message: {
          message_id: 2,
          from: { id: 999999999 }, // not owner
          chat: { id: 999999999, type: "private" },
          date: 1700000000,
          text: "unauthorized"
        }
      })
    }), env);
    expect(forbiddenWebhook.status).toBe(403);
    expect(await forbiddenWebhook.json()).toEqual({ error: "forbidden_unauthorized_owner" });

    // 3. Unauthenticated pull
    const unauthPull = await worker.fetch(new Request("http://localhost/api/v1/sync/pull"), env);
    expect(unauthPull.status).toBe(401);
    expect(await unauthPull.json()).toEqual({ error: "unauthorized" });

    // 4. Unauthenticated confirm
    const unauthConfirm = await worker.fetch(new Request("http://localhost/api/v1/sync/confirm", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ consumer_id: "c", confirmed_seq: 1 })
    }), env);
    expect(unauthConfirm.status).toBe(401);
    expect(await unauthConfirm.json()).toEqual({ error: "unauthorized" });
  });

  it("Preserves successful endpoint functionality end-to-end", async () => {
    // 1. Ingest valid capture
    const captureReq = new Request("http://localhost/api/v1/captures", {
      method: "POST",
      headers: {
        "Content-Type": "application/json",
        "Authorization": "Bearer test-sync-bearer-token"
      },
      body: JSON.stringify({
        source: "cli",
        external_id: "success-test-1",
        payload: { raw_text: "verified capture" }
      })
    });
    const captureRes = await worker.fetch(captureReq, env);
    expect(captureRes.status).toBe(200);
    expect(await captureRes.json()).toMatchObject({ status: "captured", source: "cli", external_id: "success-test-1" });

    // 2. Pull valid capture
    const pullReq = new Request("http://localhost/api/v1/sync/pull?after=0&limit=10", {
      method: "GET",
      headers: { "Authorization": "Bearer test-sync-bearer-token" }
    });
    const pullRes = await worker.fetch(pullReq, env);
    expect(pullRes.status).toBe(200);
    const pullBody = await pullRes.json() as { captures: Array<{ seq: number; external_id: string }>; server_head_seq: number };
    expect(pullBody.captures.length).toBe(1);
    expect(pullBody.captures[0].external_id).toBe("success-test-1");
    expect(pullBody.server_head_seq).toBe(1);

    // 3. Confirm valid capture
    const confirmReq = new Request("http://localhost/api/v1/sync/confirm", {
      method: "POST",
      headers: {
        "Content-Type": "application/json",
        "Authorization": "Bearer test-sync-bearer-token"
      },
      body: JSON.stringify({
        consumer_id: "laptop-main",
        confirmed_seq: 1
      })
    });
    const confirmRes = await worker.fetch(confirmReq, env);
    expect(confirmRes.status).toBe(200);
    expect(await confirmRes.json()).toMatchObject({
      consumer_id: "laptop-main",
      confirmed_seq: 1,
      status: "confirmed"
    });
  });
});
