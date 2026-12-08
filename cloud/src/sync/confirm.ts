import { ConfirmRequest, ConfirmResponse, Env } from "../types";
import { isValidUuidV4, jsonResponse, requireMethodAndAuth } from "./http";

export async function handleSyncConfirm(request: Request, env: Env): Promise<Response> {
  const authError = requireMethodAndAuth(request, env, "POST");
  if (authError) return authError;

  let body: ConfirmRequest;
  try {
    body = await request.json();
  } catch {
    return jsonResponse({ error: "invalid_json_payload" }, 400);
  }

  if (!body || typeof body !== "object" || Array.isArray(body)) {
    return jsonResponse({ error: "invalid_request_body" }, 400);
  }

  const { consumer_id, confirmed_seq, confirmed_mutation_seq } = body;
  if (
    !consumer_id ||
    typeof consumer_id !== "string" ||
    consumer_id.trim().length === 0 ||
    consumer_id.trim().length > 128
  ) {
    return jsonResponse(
      {
        error: "invalid_consumer_id",
        message: "consumer_id must be a non-empty string up to 128 characters"
      },
      400
    );
  }
  const consumerId = consumer_id.trim();

  // Phase 6 compatibility: capture-only confirmations may use opaque consumer_id (e.g. 'laptop-main').
  // Entity mutation acknowledgements require a strict UUID v4 per ADR 008.
  if (confirmed_mutation_seq !== undefined && !isValidUuidV4(consumerId)) {
    return jsonResponse(
      {
        error: "invalid_consumer_id",
        message: `consumer_id must be a valid UUID v4 string when confirming entity mutations; received: '${consumerId}'`
      },
      400
    );
  }

  const canonicalConsumerId =
    confirmed_mutation_seq !== undefined ? consumerId.toLowerCase() : consumerId;

  if (confirmed_seq === undefined && confirmed_mutation_seq === undefined) {
    return jsonResponse(
      {
        error: "missing_confirmation_sequence",
        message: "Either confirmed_seq or confirmed_mutation_seq must be provided"
      },
      400
    );
  }

  if (
    confirmed_seq !== undefined &&
    (typeof confirmed_seq !== "number" || !Number.isInteger(confirmed_seq) || confirmed_seq < 0)
  ) {
    return jsonResponse({ error: "invalid_confirmed_seq" }, 400);
  }

  if (
    confirmed_mutation_seq !== undefined &&
    (typeof confirmed_mutation_seq !== "number" ||
      !Number.isInteger(confirmed_mutation_seq) ||
      confirmed_mutation_seq < 0)
  ) {
    return jsonResponse({ error: "invalid_confirmed_mutation_seq" }, 400);
  }

  try {
    // Batch high-water mark lookups into 1 D1 round-trip
    const headQueries: D1PreparedStatement[] = [];
    const checkCapture = confirmed_seq !== undefined;
    const checkMutation = confirmed_mutation_seq !== undefined;

    if (checkCapture) {
      headQueries.push(
        env.DB.prepare("SELECT value AS head_seq FROM bridge_metadata WHERE key = 'last_issued_seq'")
      );
    }
    if (checkMutation) {
      headQueries.push(
        env.DB.prepare(
          "SELECT value AS head_seq FROM bridge_metadata WHERE key = 'last_entity_mutation_seq'"
        )
      );
    }

    const headResults = await env.DB.batch(headQueries);
    let idx = 0;

    if (checkCapture) {
      const row = (headResults[idx++]?.results?.[0] ?? null) as { head_seq?: unknown } | null;
      const headSeq = row && typeof row.head_seq === "number" ? row.head_seq : 0;
      if (confirmed_seq! > headSeq) {
        return jsonResponse(
          {
            error: "future_sequence_rejected",
            message: `confirmed_seq ${confirmed_seq} exceeds durable sequence high-water mark ${headSeq}`
          },
          400
        );
      }
    }

    if (checkMutation) {
      const row = (headResults[idx++]?.results?.[0] ?? null) as { head_seq?: unknown } | null;
      const serverHeadMutationSeq = row && typeof row.head_seq === "number" ? row.head_seq : 0;
      if (confirmed_mutation_seq! > serverHeadMutationSeq) {
        return jsonResponse(
          {
            error: "future_sequence_rejected",
            message: `confirmed_mutation_seq ${confirmed_mutation_seq} exceeds durable sequence high-water mark ${serverHeadMutationSeq}`
          },
          400
        );
      }
    }

    const now = Math.floor(Date.now() / 1000);
    const d1Statements: D1PreparedStatement[] = [];

    if (confirmed_seq !== undefined) {
      const sevenDaysAgo = now - 7 * 86400;

      d1Statements.push(
        env.DB.prepare(`
          INSERT INTO consumer_watermarks (consumer_id, durable_upto, confirmed_at)
          VALUES (?, ?, ?)
          ON CONFLICT(consumer_id) DO UPDATE SET
            durable_upto = MAX(consumer_watermarks.durable_upto, excluded.durable_upto),
            confirmed_at = excluded.confirmed_at
        `).bind(canonicalConsumerId, confirmed_seq, now)
      );

      d1Statements.push(
        env.DB.prepare(`
          UPDATE captures
             SET confirmed_at = ?
           WHERE seq <= ? AND confirmed_at IS NULL
        `).bind(now, confirmed_seq)
      );

      d1Statements.push(
        env.DB.prepare(`
          DELETE FROM captures
           WHERE confirmed_at IS NOT NULL AND confirmed_at <= ?
        `).bind(sevenDaysAgo)
      );

      d1Statements.push(
        env.DB.prepare(`
          DELETE FROM source_dedup_log
           WHERE expires_at <= ?
        `).bind(now)
      );
    }

    if (confirmed_mutation_seq !== undefined) {
      d1Statements.push(
        env.DB.prepare(`
          INSERT INTO device_cursors (device_id, last_acked_mutation_seq, updated_at)
          VALUES (?, ?, ?)
          ON CONFLICT(device_id) DO UPDATE SET
            last_acked_mutation_seq = MAX(device_cursors.last_acked_mutation_seq, excluded.last_acked_mutation_seq),
            updated_at = excluded.updated_at
        `).bind(canonicalConsumerId, confirmed_mutation_seq, now)
      );
    }

    await env.DB.batch(d1Statements);

    const responsePayload: ConfirmResponse = {
      consumer_id: canonicalConsumerId,
      confirmed_at: now,
      status: "confirmed"
    };

    if (confirmed_seq !== undefined) {
      responsePayload.confirmed_seq = confirmed_seq;
    }

    if (confirmed_mutation_seq !== undefined) {
      responsePayload.confirmed_mutation_seq = confirmed_mutation_seq;
    }

    return jsonResponse(responsePayload, 200);
  } catch (err: unknown) {
    console.error("[SyncConfirm] Internal error:", err);
    return jsonResponse(
      {
        error: "confirmation_failed",
        message: "An internal error occurred while confirming captures."
      },
      500
    );
  }
}
