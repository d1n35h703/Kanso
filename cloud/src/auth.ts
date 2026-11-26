import { Env } from "./types";

export function validateTelegramWebhookSecret(request: Request, env: Env): boolean {
  const secret = request.headers.get("X-Telegram-Bot-Api-Secret-Token");
  return Boolean(secret && secret === env.TELEGRAM_WEBHOOK_SECRET);
}

export function validateTelegramOwner(fromId: number | undefined, env: Env): boolean {
  if (fromId === undefined || fromId === null) {
    return false;
  }
  return String(fromId) === env.TELEGRAM_OWNER_ID;
}

export function validateSyncBearerToken(request: Request, env: Env): boolean {
  const authHeader = request.headers.get("Authorization");
  if (!authHeader || !authHeader.startsWith("Bearer ")) {
    return false;
  }
  const token = authHeader.substring(7).trim();
  return Boolean(token && token === env.SYNC_BEARER_TOKEN);
}
