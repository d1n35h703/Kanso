use crate::error::AppError;
use std::collections::HashMap;
use std::sync::{LazyLock, Mutex};
use std::time::{Duration, Instant};

const MAX_CACHE_ENTRIES: usize = 512;

pub struct MetadataCache {
    entries: HashMap<String, (String, Instant)>,
}

impl MetadataCache {
    pub fn new() -> Self {
        Self {
            entries: HashMap::new(),
        }
    }

    pub fn get(&mut self, key: &str) -> Option<String> {
        if let Some((val, expires_at)) = self.entries.get(key) {
            if Instant::now() < *expires_at {
                return Some(val.clone());
            } else {
                self.entries.remove(key);
            }
        }
        None
    }

    pub fn insert(&mut self, key: String, value: String, ttl: Duration) {
        let now = Instant::now();
        if self.entries.len() >= MAX_CACHE_ENTRIES {
            // Evict expired entries first; if still full, evict oldest-expiring entry
            self.entries.retain(|_, (_, exp)| *exp > now);
            if self.entries.len() >= MAX_CACHE_ENTRIES {
                if let Some(oldest_key) = self
                    .entries
                    .iter()
                    .min_by_key(|(_, (_, exp))| *exp)
                    .map(|(k, _)| k.clone())
                {
                    self.entries.remove(&oldest_key);
                }
            }
        }
        let expires_at = now + ttl;
        self.entries.insert(key, (value, expires_at));
    }

    pub fn clear(&mut self) {
        self.entries.clear();
    }
}

pub static GLOBAL_METADATA_CACHE: LazyLock<Mutex<MetadataCache>> =
    LazyLock::new(|| Mutex::new(MetadataCache::new()));

// ============================================================================
// Zero-Cost Provider Rate Limiters (Leaky Bucket / Minimum Delay)
// ============================================================================

struct RateLimiter {
    min_interval: Duration,
    last_request: Option<Instant>,
}

impl RateLimiter {
    fn new(min_interval: Duration) -> Self {
        Self {
            min_interval,
            last_request: None,
        }
    }

    fn remaining_wait(&self) -> Option<Duration> {
        let now = Instant::now();
        if let Some(last) = self.last_request {
            let next_allowed = last + self.min_interval;
            if now < next_allowed {
                return Some(next_allowed - now);
            }
        }
        None
    }

    fn check_and_record(&mut self) -> Result<(), AppError> {
        let now = Instant::now();
        if let Some(last) = self.last_request {
            if now < last + self.min_interval {
                let wait_ms = (last + self.min_interval - now).as_millis();
                return Err(AppError::System(format!(
                    "Rate limit guard active. Please wait {}ms before next query.",
                    wait_ms
                )));
            }
        }
        self.last_request = Some(now);
        Ok(())
    }
}

struct ProviderRateLimiters {
    tmdb: RateLimiter,        // 40 req / 10s -> 250ms interval
    anilist: RateLimiter,     // 30 req / 60s -> 500ms interval
    openlibrary: RateLimiter, // 1-3 req / 1s -> 350ms interval
    steam: RateLimiter,       // 1 req / 1s -> 350ms interval
}

static RATE_LIMITERS: LazyLock<Mutex<ProviderRateLimiters>> = LazyLock::new(|| {
    Mutex::new(ProviderRateLimiters {
        tmdb: RateLimiter::new(Duration::from_millis(250)),
        anilist: RateLimiter::new(Duration::from_millis(500)),
        openlibrary: RateLimiter::new(Duration::from_millis(350)),
        steam: RateLimiter::new(Duration::from_millis(350)),
    })
});

pub fn check_rate_limit(provider: &str) -> Result<(), AppError> {
    let mut limiters = RATE_LIMITERS
        .lock()
        .map_err(|_| AppError::System("Rate limiter lock poisoned".to_string()))?;

    match provider {
        "tmdb" => limiters.tmdb.check_and_record(),
        "anilist" => limiters.anilist.check_and_record(),
        "openlibrary" => limiters.openlibrary.check_and_record(),
        "steam" => limiters.steam.check_and_record(),
        _ => Ok(()),
    }
}

/// Sleeps only for the remaining rate-limit cooldown (if any) before a chained provider request.
pub async fn wait_for_rate_limit(provider: &str) {
    let wait = {
        let Ok(limiters) = RATE_LIMITERS.lock() else {
            return;
        };
        match provider {
            "tmdb" => limiters.tmdb.remaining_wait(),
            "anilist" => limiters.anilist.remaining_wait(),
            "openlibrary" => limiters.openlibrary.remaining_wait(),
            "steam" => limiters.steam.remaining_wait(),
            _ => None,
        }
    };
    if let Some(dur) = wait {
        tokio::time::sleep(dur + Duration::from_millis(15)).await;
    }
}
