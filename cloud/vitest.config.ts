import { defineWorkersConfig } from "@cloudflare/vitest-pool-workers/config";

export default defineWorkersConfig({
  test: {
    poolOptions: {
      workers: {
        wrangler: { configPath: "./wrangler.toml" },
        miniflare: {
          bindings: {
            TELEGRAM_WEBHOOK_SECRET: "test-webhook-secret",
            TELEGRAM_OWNER_ID: "123456789",
            SYNC_BEARER_TOKEN: "test-sync-bearer-token"
          }
        }
      }
    }
  }
});
