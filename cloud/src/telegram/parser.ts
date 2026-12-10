import { GenericCapturePayload, TelegramMessage } from "../types";

const URL_REGEX = /(https?:\/\/[^\s]+)/i;
const COMMAND_REGEX = /^(\/[a-zA-Z0-9_]+)(?:@[a-zA-Z0-9_]+)?(?:\s+([\s\S]*))?$/;

export const CATEGORY_COMMAND_PROMPTS: Record<
  string,
  { label: string; prompt: string; placeholder: string }
> = {
  "/movie": {
    label: "movie",
    prompt: "Send the movie name:",
    placeholder: "Type movie name...",
  },
  "/book": {
    label: "book",
    prompt: "Send the book name:",
    placeholder: "Type book title...",
  },
  "/series": {
    label: "series",
    prompt: "Send the series name:",
    placeholder: "Type TV series name...",
  },
  "/anime": {
    label: "anime",
    prompt: "Send the anime name:",
    placeholder: "Type anime title...",
  },
  "/game": {
    label: "game",
    prompt: "Send the game name:",
    placeholder: "Type game title...",
  },
  "/website": {
    label: "website",
    prompt: "Send the website link:",
    placeholder: "Paste https://...",
  },
  "/web": {
    label: "website",
    prompt: "Send the website link:",
    placeholder: "Paste https://...",
  },
  "/idea": {
    label: "idea",
    prompt: "Send your idea:",
    placeholder: "Type your idea...",
  },
  "/project": {
    label: "project",
    prompt: "Send the project name or note:",
    placeholder: "Type project details...",
  },
};

/**
 * Returns the normalized command (e.g. "/movie") if the message is ONLY a bare command
 * with no text after it (happens when tapping a command from Telegram's "/" menu).
 */
export function detectBareCommand(text: string): string | null {
  const trimmed = text.trim();
  const match = trimmed.match(COMMAND_REGEX);
  if (!match) return null;
  const cmd = match[1].toLowerCase();
  const rest = (match[2] || "").trim();
  return rest.length === 0 ? cmd : null;
}

/**
 * Resolves the category command when the user replies to a bot force_reply prompt.
 */
export function resolveCommandFromReply(replyText?: string): string | undefined {
  if (!replyText) return undefined;
  const trimmed = replyText.trim();
  for (const [cmd, info] of Object.entries(CATEGORY_COMMAND_PROMPTS)) {
    if (info.prompt === trimmed) {
      return cmd;
    }
  }
  return undefined;
}

export function parseTelegramMessage(message: TelegramMessage): GenericCapturePayload {
  let rawText = (message.text || message.caption || "").trim();

  let command: string | undefined;
  const commandMatch = rawText.match(COMMAND_REGEX);
  if (commandMatch) {
    command = commandMatch[1].toLowerCase();
  } else {
    const replyCmd = resolveCommandFromReply(message.reply_to_message?.text);
    if (replyCmd) {
      command = replyCmd;
      rawText = `${replyCmd} ${rawText}`.trim();
    }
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
    telegram_date: message.date,
  };
}
