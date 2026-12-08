import { Env, TelegramUpdate } from "../types";
import { validateTelegramWebhookSecret, validateTelegramOwner, validateSyncBearerToken } from "../auth";
import {
  CATEGORY_COMMAND_PROMPTS,
  detectBareCommand,
  parseTelegramMessage,
} from "./parser";

export async function handleTelegramWebhook(request: Request, env: Env): Promise<Response> {
  if (request.method !== "POST") {
    return new Response(JSON.stringify({ error: "method_not_allowed" }), {
      status: 405,
      headers: { "Content-Type": "application/json" }
    });
  }

  // 1. Edge Webhook Secret Validation
  if (!validateTelegramWebhookSecret(request, env)) {
    return new Response(JSON.stringify({ error: "unauthorized_webhook_secret" }), {
      status: 401,
      headers: { "Content-Type": "application/json" }
    });
  }

  let update: TelegramUpdate;
  try {
    update = await request.json();
  } catch {
    return new Response(JSON.stringify({ error: "invalid_json_payload" }), {
      status: 400,
      headers: { "Content-Type": "application/json" }
    });
  }

  if (!update || typeof update.update_id !== "number") {
    return new Response(JSON.stringify({ error: "missing_update_id" }), {
      status: 400,
      headers: { "Content-Type": "application/json" }
    });
  }

  const message = update.message || update.edited_message || update.channel_post;
  if (!message) {
    // Non-message update (e.g. poll, inline query); safely acknowledge without storing
    return new Response(JSON.stringify({ status: "ignored_non_message_update" }), {
      status: 200,
      headers: { "Content-Type": "application/json" }
    });
  }

  // 2. Numeric Owner ID Validation
  if (!validateTelegramOwner(message.from?.id, env)) {
    return new Response(JSON.stringify({ error: "forbidden_unauthorized_owner" }), {
      status: 403,
      headers: { "Content-Type": "application/json" }
    });
  }

  // 3. Handle bare slash commands (e.g., tapping "/movie" in Telegram's menu without a title)
  // Instead of saving an empty capture to D1, reply via Telegram's webhook response API
  // with force_reply so Telegram opens the input box for the actual title.
  const rawText = (message.text || message.caption || "").trim();
  const bareCmd = detectBareCommand(rawText);
  if (bareCmd) {
    if (bareCmd === "/start" || bareCmd === "/help") {
      return new Response(
        JSON.stringify({
          method: "sendMessage",
          chat_id: message.chat.id,
          text: "Send any title or link directly, or tap a command like /movie, /book, /series, /anime, /game, /website, /idea, or /project.",
        }),
        { status: 200, headers: { "Content-Type": "application/json" } }
      );
    }

    if (bareCmd === "/cancel") {
      return new Response(
        JSON.stringify({
          method: "sendMessage",
          chat_id: message.chat.id,
          text: "Cancelled.",
        }),
        { status: 200, headers: { "Content-Type": "application/json" } }
      );
    }

    const promptInfo = CATEGORY_COMMAND_PROMPTS[bareCmd];
    if (promptInfo) {
      return new Response(
        JSON.stringify({
          method: "sendMessage",
          chat_id: message.chat.id,
          text: promptInfo.prompt,
          reply_markup: {
            force_reply: true,
            input_field_placeholder: promptInfo.placeholder,
          },
        }),
        { status: 200, headers: { "Content-Type": "application/json" } }
      );
    }
  }

  const externalId = String(update.update_id);
  const payload = parseTelegramMessage(message);

  return persistGenericCapture("telegram", externalId, payload, env);
}

export async function handleGenericCapture(request: Request, env: Env): Promise<Response> {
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

  let body: { source?: string; external_id?: string; payload?: unknown };
  try {
    body = await request.json();
  } catch {
    return new Response(JSON.stringify({ error: "invalid_json_payload" }), {
      status: 400,
      headers: { "Content-Type": "application/json" }
    });
  }

  if (!body || typeof body !== "object" || Array.isArray(body)) {
    return new Response(JSON.stringify({ error: "invalid_json_payload" }), {
      status: 400,
      headers: { "Content-Type": "application/json" }
    });
  }

  const { source, external_id, payload } = body;
  if (!source || !['telegram', 'mobile', 'web', 'cli'].includes(source)) {
    return new Response(JSON.stringify({ error: "invalid_source" }), {
      status: 400,
      headers: { "Content-Type": "application/json" }
    });
  }

  if (!external_id || typeof external_id !== "string" || external_id.trim().length === 0) {
    return new Response(JSON.stringify({ error: "invalid_external_id" }), {
      status: 400,
      headers: { "Content-Type": "application/json" }
    });
  }

  if (!payload || typeof payload !== "object") {
    return new Response(JSON.stringify({ error: "invalid_payload" }), {
      status: 400,
      headers: { "Content-Type": "application/json" }
    });
  }

  return persistGenericCapture(source, external_id.trim(), payload, env);
}

async function persistGenericCapture(
  source: string,
  externalId: string,
  payload: unknown,
  env: Env
): Promise<Response> {
  try {
    // Step A: Check source_dedup_log for existing capture within 30-day window
    const existing = await env.DB.prepare(
      "SELECT 1 FROM source_dedup_log WHERE source = ? AND external_id = ?"
    ).bind(source, externalId).first();

    if (existing) {
      return new Response(JSON.stringify({
        status: "already_received",
        source,
        external_id: externalId
      }), {
        status: 200,
        headers: { "Content-Type": "application/json" }
      });
    }

    const now = Math.floor(Date.now() / 1000);
    const expiresAt = now + (30 * 86400); // 30-day deduplication memory

    // Step B: Atomically record deduplication entry and capture row in D1
    // The trg_captures_advance_head_seq trigger atomically advances bridge_metadata.last_issued_seq
    await env.DB.batch([
      env.DB.prepare(
        "INSERT INTO source_dedup_log (source, external_id, first_seen_at, expires_at) VALUES (?, ?, ?, ?)"
      ).bind(source, externalId, now, expiresAt),
      env.DB.prepare(
        "INSERT INTO captures (source, external_id, payload, received_at) VALUES (?, ?, ?, ?)"
      ).bind(source, externalId, JSON.stringify(payload), now)
    ]);

    return new Response(JSON.stringify({
      status: "captured",
      source,
      external_id: externalId
    }), {
      status: 200,
      headers: { "Content-Type": "application/json" }
    });
  } catch (err: unknown) {
    // If uniqueness constraint was hit concurrently, treat as already received
    const errMsg = String(err);
    if (errMsg.includes("UNIQUE constraint failed") || errMsg.includes("PRIMARY KEY constraint failed")) {
      return new Response(JSON.stringify({
        status: "already_received",
        source,
        external_id: externalId
      }), {
        status: 200,
        headers: { "Content-Type": "application/json" }
      });
    }

    console.error("[PersistCapture] Internal error:", err);
    return new Response(JSON.stringify({
      error: "persistence_failed",
      message: "An internal error occurred while persisting capture."
    }), {
      status: 503,
      headers: { "Content-Type": "application/json" }
    });
  }
}
