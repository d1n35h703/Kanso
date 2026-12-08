import { Env } from "./types";

function constantTimeEqual(a: string, b: string): boolean {
  const enc = new TextEncoder();
  const bufA = enc.encode(a);
  const bufB = enc.encode(b);
  const maxLen = Math.max(bufA.length, bufB.length);
  let diff = bufA.length ^ bufB.length;
  for (let i = 0; i < maxLen; i++) {
    diff |= (bufA[i] ?? 0) ^ (bufB[i] ?? 0);
  }
  return diff === 0;
}

export function validateTelegramWebhookSecret(request: Request, env: Env): boolean {
  const secret = request.headers.get("X-Telegram-Bot-Api-Secret-Token");
  if (!secret || !env.TELEGRAM_WEBHOOK_SECRET) {
    return false;
  }
  return constantTimeEqual(secret, env.TELEGRAM_WEBHOOK_SECRET);
}

export function validateTelegramOwner(fromId: number | undefined, env: Env): boolean {
  if (fromId === undefined || fromId === null || !env.TELEGRAM_OWNER_ID) {
    return false;
  }
  return constantTimeEqual(String(fromId), env.TELEGRAM_OWNER_ID);
}

export function validateSyncBearerToken(request: Request, env: Env): boolean {
  const authHeader = request.headers.get("Authorization");
  if (!authHeader || !authHeader.startsWith("Bearer ")) {
    return false;
  }
  const token = authHeader.substring(7).trim();
  if (!token || !env.SYNC_BEARER_TOKEN) {
    return false;
  }
  return constantTimeEqual(token, env.SYNC_BEARER_TOKEN);
}
