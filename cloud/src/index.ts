import { Env } from "./types";
import { handleTelegramWebhook, handleGenericCapture } from "./telegram/webhook";
import { handleSyncPull } from "./sync/pull";
import { handleSyncConfirm } from "./sync/confirm";
import { handleSyncPush } from "./sync/push";

export default {
  async fetch(request: Request, env: Env): Promise<Response> {
    const url = new URL(request.url);
    const path = url.pathname;

    if (path === "/webhooks/telegram") {
      return handleTelegramWebhook(request, env);
    }

    if (path === "/api/v1/captures") {
      return handleGenericCapture(request, env);
    }

    if (path === "/api/v1/sync/pull") {
      return handleSyncPull(request, env);
    }

    if (path === "/api/v1/sync/confirm") {
      return handleSyncConfirm(request, env);
    }

    if (path === "/api/v1/sync/push") {
      return handleSyncPush(request, env);
    }

    if (path === "/health" || path === "/") {
      return new Response(JSON.stringify({ status: "ok", service: "personal-hub-api" }), {
        status: 200,
        headers: { "Content-Type": "application/json" }
      });
    }

    return new Response(JSON.stringify({ error: "not_found", path }), {
      status: 404,
      headers: { "Content-Type": "application/json" }
    });
  }
};
