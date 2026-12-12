use crate::error::AppError;
use serde::{Deserialize, Serialize};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

pub const DEFAULT_FREE_DAILY_LIMIT: u32 = 1500;
pub const DEFAULT_FREE_RPM_LIMIT: u32 = 15;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QuotaStatus {
    pub requests_today: u32,
    pub daily_limit: u32,
    pub requests_remaining_today: u32,
    pub requests_current_minute: u32,
    pub rpm_limit: u32,
    pub cost_incurred_inr: f64, // Strictly 0.0
    pub is_exhausted: bool,
    pub is_rate_limited: bool,
    pub rate_limited_seconds_remaining: u64,
}

struct QuotaState {
    requests_today: u32,
    daily_limit: u32,
    requests_this_minute: u32,
    rpm_limit: u32,
    current_day_epoch: u64,
    current_minute_epoch: u64,
    backoff_until_epoch: u64,
}

pub struct ZeroCostQuotaManager {
    state: Mutex<QuotaState>,
}

impl Default for ZeroCostQuotaManager {
    fn default() -> Self {
        Self::new(DEFAULT_FREE_DAILY_LIMIT, DEFAULT_FREE_RPM_LIMIT)
    }
}

impl ZeroCostQuotaManager {
    pub fn new(daily_limit: u32, rpm_limit: u32) -> Self {
        let now = now_secs();
        Self {
            state: Mutex::new(QuotaState {
                requests_today: 0,
                daily_limit,
                requests_this_minute: 0,
                rpm_limit,
                current_day_epoch: now / 86400,
                current_minute_epoch: now / 60,
                backoff_until_epoch: 0,
            }),
        }
    }

    /// Checks quota availability and consumes a slot if permitted.
    /// Strictly rejects if limits are reached, guaranteeing ₹0 spend with zero paid fallback.
    pub fn check_and_consume(&self) -> Result<QuotaStatus, AppError> {
        let mut state = self
            .state
            .lock()
            .map_err(|_| AppError::System("Quota manager lock poisoned".to_string()))?;
        let now = now_secs();
        let current_day = now / 86400;
        let current_minute = now / 60;

        // Roll over daily counter if a new day has started
        if current_day != state.current_day_epoch {
            state.requests_today = 0;
            state.current_day_epoch = current_day;
        }

        // Roll over minute counter if a new minute has started
        if current_minute != state.current_minute_epoch {
            state.requests_this_minute = 0;
            state.current_minute_epoch = current_minute;
        }

        // Check active rate-limit backoff
        if now < state.backoff_until_epoch {
            let remaining = state.backoff_until_epoch - now;
            return Err(AppError::System(format!(
                "Cloud provider rate limit active. Retry available in {} seconds. Cloud budget is ₹0; paid overages are disabled.",
                remaining
            )));
        }

        // Check daily free quota exhaustion
        if state.requests_today >= state.daily_limit {
            return Err(AppError::System(format!(
                "Free cloud daily quota reached ({}/{} requests). Work must be routed to local Ollama or deferred. Zero paid fallback invariant enforced.",
                state.requests_today, state.daily_limit
            )));
        }

        // Check per-minute rate limit
        if state.requests_this_minute >= state.rpm_limit {
            return Err(AppError::System(format!(
                "Free cloud rate limit reached ({}/{} RPM). Work deferred to protect ₹0 budget.",
                state.requests_this_minute, state.rpm_limit
            )));
        }

        // Consume one request slot
        state.requests_today += 1;
        state.requests_this_minute += 1;

        let requests_remaining = state.daily_limit.saturating_sub(state.requests_today);

        Ok(QuotaStatus {
            requests_today: state.requests_today,
            daily_limit: state.daily_limit,
            requests_remaining_today: requests_remaining,
            requests_current_minute: state.requests_this_minute,
            rpm_limit: state.rpm_limit,
            cost_incurred_inr: 0.0,
            is_exhausted: state.requests_today >= state.daily_limit,
            is_rate_limited: false,
            rate_limited_seconds_remaining: 0,
        })
    }

    /// Records a 429 rate limit received from a cloud provider to throttle requests safely.
    pub fn record_rate_limit_backoff(&self, backoff_secs: u64) {
        let mut state = self.state.lock().unwrap_or_else(|e| e.into_inner());
        let now = now_secs();
        state.backoff_until_epoch = now + backoff_secs;
    }

    /// Returns the current quota status without consuming an allowance.
    pub fn get_status(&self) -> QuotaStatus {
        let state = self.state.lock().unwrap_or_else(|e| e.into_inner());
        let now = now_secs();
        let current_day = now / 86400;
        let current_minute = now / 60;

        let requests_today = if current_day == state.current_day_epoch {
            state.requests_today
        } else {
            0
        };

        let requests_this_minute = if current_minute == state.current_minute_epoch {
            state.requests_this_minute
        } else {
            0
        };

        let backoff_active = now < state.backoff_until_epoch;
        let rpm_exhausted = requests_this_minute >= state.rpm_limit;
        let is_rate_limited = backoff_active || rpm_exhausted;
        let rate_limited_seconds_remaining = if backoff_active {
            state.backoff_until_epoch - now
        } else if rpm_exhausted {
            60 - (now % 60)
        } else {
            0
        };

        let remaining = state.daily_limit.saturating_sub(requests_today);

        QuotaStatus {
            requests_today,
            daily_limit: state.daily_limit,
            requests_remaining_today: remaining,
            requests_current_minute: requests_this_minute,
            rpm_limit: state.rpm_limit,
            cost_incurred_inr: 0.0,
            is_exhausted: requests_today >= state.daily_limit,
            is_rate_limited,
            rate_limited_seconds_remaining,
        }
    }
}

fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}
