import { Env } from "../types";
import { validateSyncBearerToken } from "../auth";

export const UUID_V4_REGEX = /^[0-9a-f]{8}-[0-9a-f]{4}-4[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$/i;
export const MAX_SYNC_PAYLOAD_BYTES = 2 * 1024 * 1024;

export function isValidUuidV4(value: string): boolean {
  return UUID_V4_REGEX.test(value);
}

export function jsonResponse(payload: unknown, status = 200): Response {
  return new Response(JSON.stringify(payload), {
    status,
    headers: { "Content-Type": "application/json" }
  });
}

export function requireMethodAndAuth(
  request: Request,
  env: Env,
  expectedMethod: "GET" | "POST"
): Response | null {
  if (request.method !== expectedMethod) {
    return jsonResponse({ error: "method_not_allowed" }, 405);
  }
  if (!validateSyncBearerToken(request, env)) {
    return jsonResponse({ error: "unauthorized" }, 401);
  }
  return null;
}

export function safeJsonParse<T>(raw: string, fallback: T): T {
  try {
    return JSON.parse(raw) as T;
  } catch {
    return fallback;
  }
}

export async function parseJsonBodyWithLimit<T>(
  request: Request,
  maxBytes = MAX_SYNC_PAYLOAD_BYTES
): Promise<{ ok: true; data: T } | { ok: false; response: Response }> {
  const contentLength = request.headers.get("Content-Length");
  if (contentLength && parseInt(contentLength, 10) > maxBytes) {
    return {
      ok: false,
      response: jsonResponse(
        { error: "payload_too_large", message: "Request body exceeds 2MB limit" },
        413
      )
    };
  }

  try {
    const rawBuf = await request.arrayBuffer();
    if (rawBuf.byteLength > maxBytes) {
      return {
        ok: false,
        response: jsonResponse(
          { error: "payload_too_large", message: "Request body exceeds 2MB limit" },
          413
        )
      };
    }
    const parsed = JSON.parse(new TextDecoder().decode(rawBuf)) as T;
    return { ok: true, data: parsed };
  } catch {
    return {
      ok: false,
      response: jsonResponse({ error: "invalid_json_payload" }, 400)
    };
  }
}
