import { ConfirmRequest, ConfirmResponse, Env } from "../types";
import { validateSyncBearerToken } from "../auth";

const UUID_V4_REGEX = /^[0-9a-f]{8}-[0-9a-f]{4}-4[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$/i;

export async function handleSyncConfirm(request: Request, env: Env): Promise<Response> {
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

  let body: ConfirmRequest;
  try {
    body = await request.json();
  } catch {
    return new Response(JSON.stringify({ error: "invalid_json_payload" }), {
      status: 400,
      headers: { "Content-Type": "application/json" }
    });
  }

  if (!body || typeof body !== "object" || Array.isArray(body)) {
    return new Response(JSON.stringify({ error: "invalid_request_body" }), {
      status: 400,
      headers: { "Content-Type": "application/json" }
    });
  }

  const { consumer_id, confirmed_seq, confirmed_mutation_seq } = body;
  if (
    !consumer_id ||
    typeof consumer_id !== "string" ||
    consumer_id.trim().length === 0 ||
    consumer_id.trim().length > 128
  ) {
    return new Response(JSON.stringify({
      error: "invalid_consumer_id",
      message: "consumer_id must be a non-empty string up to 128 characters"
    }), {
      status: 400,
      headers: { "Content-Type": "application/json" }
    });
  }
  const consumerId = consumer_id.trim();

  // Phase 6 compatibility: capture-only confirmations may use opaque consumer_id (e.g. 'laptop-main').
  // Entity mutation acknowledgements require a strict UUID v4 per ADR 008.
  if (confirmed_mutation_seq !== undefined && !UUID_V4_REGEX.test(consumerId)) {
    return new Response(JSON.stringify({
      error: "invalid_consumer_id",
      message: `consumer_id must be a valid UUID v4 string when confirming entity mutations; received: '${consumerId}'`
    }), {
      status: 400,
      headers: { "Content-Type": "application/json" }
    });
  }

  // Canonicalize validated UUID to lowercase for entity mutations; preserve exact opaque casing for Phase 6 capture confirmations
  const canonicalConsumerId = confirmed_mutation_seq !== undefined ? consumerId.toLowerCase() : consumerId;

  if (confirmed_seq === undefined && confirmed_mutation_seq === undefined) {
    return new Response(JSON.stringify({
      error: "missing_confirmation_sequence",
      message: "Either confirmed_seq or confirmed_mutation_seq must be provided"
    }), {
      status: 400,
      headers: { "Content-Type": "application/json" }
    });
  }

  if (confirmed_seq !== undefined && (typeof confirmed_seq !== "number" || !Number.isInteger(confirmed_seq) || confirmed_seq < 0)) {
    return new Response(JSON.stringify({ error: "invalid_confirmed_seq" }), {
      status: 400,
      headers: { "Content-Type": "application/json" }
    });
  }

  if (confirmed_mutation_seq !== undefined && (typeof confirmed_mutation_seq !== "number" || !Number.isInteger(confirmed_mutation_seq) || confirmed_mutation_seq < 0)) {
    return new Response(JSON.stringify({ error: "invalid_confirmed_mutation_seq" }), {
      status: 400,
      headers: { "Content-Type": "application/json" }
    });
  }

  try {
    // 2. Validate against durable sequence high-water marks (survives capture pruning)
    if (confirmed_seq !== undefined) {
      const captureHeadRow = await env.DB.prepare(
        "SELECT value AS head_seq FROM bridge_metadata WHERE key = 'last_issued_seq'"
      ).first();

      const headSeq = captureHeadRow && typeof captureHeadRow.head_seq === "number" ? captureHeadRow.head_seq : 0;

      if (confirmed_seq > headSeq) {
        return new Response(JSON.stringify({
          error: "future_sequence_rejected",
          message: `confirmed_seq ${confirmed_seq} exceeds durable sequence high-water mark ${headSeq}`
        }), {
          status: 400,
          headers: { "Content-Type": "application/json" }
        });
      }
    }

    if (confirmed_mutation_seq !== undefined) {
      const mutationHeadRow = await env.DB.prepare(
        "SELECT value AS head_seq FROM bridge_metadata WHERE key = 'last_entity_mutation_seq'"
      ).first();

      const serverHeadMutationSeq = mutationHeadRow && typeof mutationHeadRow.head_seq === "number" ? mutationHeadRow.head_seq : 0;

      if (confirmed_mutation_seq > serverHeadMutationSeq) {
        return new Response(JSON.stringify({
          error: "future_sequence_rejected",
          message: `confirmed_mutation_seq ${confirmed_mutation_seq} exceeds durable sequence high-water mark ${serverHeadMutationSeq}`
        }), {
          status: 400,
          headers: { "Content-Type": "application/json" }
        });
      }
    }

    const now = Math.floor(Date.now() / 1000);
    const d1Statements: D1PreparedStatement[] = [];

    // 3. Prepare capture confirmation statements if confirmed_seq provided
    if (confirmed_seq !== undefined) {
      const sevenDaysAgo = now - (7 * 86400);

      // Statement 1: Advance consumer watermark monotonically (never regresses)
      d1Statements.push(
        env.DB.prepare(`
          INSERT INTO consumer_watermarks (consumer_id, durable_upto, confirmed_at)
          VALUES (?, ?, ?)
          ON CONFLICT(consumer_id) DO UPDATE SET
            durable_upto = MAX(consumer_watermarks.durable_upto, excluded.durable_upto),
            confirmed_at = excluded.confirmed_at
        `).bind(canonicalConsumerId, confirmed_seq, now)
      );

      // Statement 2: Stamp confirmed_at on all captures at or below confirmed_seq
      d1Statements.push(
        env.DB.prepare(`
          UPDATE captures
             SET confirmed_at = ?
           WHERE seq <= ? AND confirmed_at IS NULL
        `).bind(now, confirmed_seq)
      );

      // Statement 3: Prune confirmed captures older than 7 days (does NOT touch bridge_metadata)
      d1Statements.push(
        env.DB.prepare(`
          DELETE FROM captures
           WHERE confirmed_at IS NOT NULL AND confirmed_at <= ?
        `).bind(sevenDaysAgo)
      );

      // Statement 4: Prune expired deduplication log entries older than 30 days
      d1Statements.push(
        env.DB.prepare(`
          DELETE FROM source_dedup_log
           WHERE expires_at <= ?
        `).bind(now)
      );
    }

    // 4. Prepare mutation confirmation statement if confirmed_mutation_seq provided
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

    // Execute atomic batch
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

    return new Response(JSON.stringify(responsePayload), {
      status: 200,
      headers: { "Content-Type": "application/json" }
    });
  } catch (err: unknown) {
    console.error("[SyncConfirm] Internal error:", err);
    return new Response(JSON.stringify({
      error: "confirmation_failed",
      message: "An internal error occurred while confirming captures."
    }), {
      status: 500,
      headers: { "Content-Type": "application/json" }
    });
  }
}
