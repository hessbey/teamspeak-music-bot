import { useBot } from './bot';

/** Default TeamSpeak nickname of the bot, shown until the bot reports its own. */
export const DEFAULT_BOT_NAME = 'WEJDENE';

/** The bot's name as it appears on TeamSpeak (nickname chosen in the settings). */
export function useBotName(): string {
  const { state } = useBot();
  return state?.bot_name || DEFAULT_BOT_NAME;
}
