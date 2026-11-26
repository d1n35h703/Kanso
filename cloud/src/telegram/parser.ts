import { GenericCapturePayload, TelegramMessage } from "../types";

const URL_REGEX = /(https?:\/\/[^\s]+)/i;
const COMMAND_REGEX = /^(\/[a-zA-Z0-9_]+)/;

export function parseTelegramMessage(message: TelegramMessage): GenericCapturePayload {
  const rawText = (message.text || message.caption || "").trim();
  
  let command: string | undefined;
  const commandMatch = rawText.match(COMMAND_REGEX);
  if (commandMatch) {
    command = commandMatch[1].toLowerCase();
  }

  let detectedUrl: string | undefined;
  const urlMatch = rawText.match(URL_REGEX);
  if (urlMatch) {
    detectedUrl = urlMatch[1];
  }

  return {
    raw_text: rawText,
    detected_url: detectedUrl,
    command,
    telegram_message_id: message.message_id,
    telegram_user_id: message.from?.id,
    telegram_date: message.date
  };
}
