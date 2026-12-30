//! Synthetic, in-memory preflight only. No network transport, credentials,
//! document payload, or provider SDK. Future adapter requires durable atomic
//! account/day reservation and verified free eligibility.
use crate::vbpl::valid_date;

pub const MODEL_ID: &str = "@cf/aisingapore/gemma-sea-lion-v4-27b-it";
pub const MAX_INPUT_TOKENS: u32 = 4000;
pub const MAX_OUTPUT_TOKENS: u32 = 500;
pub const RESERVED_NEURONS: u32 = 160;
pub const MAX_CHUNKS_PER_DAY: u32 = 6;
pub const APP_DAILY_NEURONS: u32 = 1000;
pub const ACCOUNT_FREE_DAILY_NEURONS: u32 = 10000;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CloudflareFreeGate {
    pub checked_utc_day: String,
    pub account_plan_verified_free: bool,
    pub model_available_free: bool,
    pub consumed_neurons: Option<u32>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeferredReason {
    InvalidOrStaleDay,
    MissingFreePlanOrModelProof,
    MissingOrStaleUsageProof,
    InvalidTokenBounds,
    DailyBudgetExhausted,
    ProviderBlocked,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PreparedRequest {
    pub model_id: &'static str,
    pub utc_day: String,
    pub input_tokens: u32,
    pub max_output_tokens: u32,
    pub reserved_neurons: u32,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WorkerOutcome {
    Deferred(DeferredReason),
    PreparedRequest(PreparedRequest),
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProviderFailure {
    Authorization,
    RateLimited,
    UsageExhausted,
    Uncertain,
}
#[derive(Default)]
pub struct WorkerBudget {
    utc_day: Option<String>,
    chunks: u32,
    reserved: u32,
    account_consumed_high_water: u32,
    blocked_day: bool,
    blocked_authorization: bool,
}
impl WorkerBudget {
    /// Reserve before dispatch. Include the complete prompt in the count,
    /// measured by verified tokenizer for this model. Never refund on failure.
    pub fn prepare(
        &mut self,
        utc_day: &str,
        gate: &CloudflareFreeGate,
        exact_input_tokens: Option<u32>,
        max_output_tokens: u32,
    ) -> WorkerOutcome {
        use DeferredReason as Reason;
        if !valid_date(utc_day)
            || gate.checked_utc_day != utc_day
            || self.utc_day.as_deref().is_some_and(|d| utc_day < d)
        {
            return WorkerOutcome::Deferred(Reason::InvalidOrStaleDay);
        }
        if self.utc_day.as_deref() != Some(utc_day) {
            self.utc_day = Some(utc_day.to_owned());
            self.chunks = 0;
            self.reserved = 0;
            self.account_consumed_high_water = 0;
            self.blocked_day = false;
        }
        if self.blocked_authorization || self.blocked_day {
            return WorkerOutcome::Deferred(Reason::ProviderBlocked);
        }
        if !gate.account_plan_verified_free || !gate.model_available_free {
            return WorkerOutcome::Deferred(Reason::MissingFreePlanOrModelProof);
        }
        let Some(consumed) = gate.consumed_neurons else {
            return WorkerOutcome::Deferred(Reason::MissingOrStaleUsageProof);
        };
        if consumed < self.account_consumed_high_water {
            return WorkerOutcome::Deferred(Reason::MissingOrStaleUsageProof);
        }
        self.account_consumed_high_water = consumed;
        let Some(input_tokens) = exact_input_tokens else {
            return WorkerOutcome::Deferred(Reason::InvalidTokenBounds);
        };
        if !(1..=MAX_INPUT_TOKENS).contains(&input_tokens)
            || !(1..=MAX_OUTPUT_TOKENS).contains(&max_output_tokens)
        {
            return WorkerOutcome::Deferred(Reason::InvalidTokenBounds);
        }
        // Later usage might already include some reservations; count both.
        let next_reserved = self.reserved + RESERVED_NEURONS;
        if self.chunks >= MAX_CHUNKS_PER_DAY
            || next_reserved > APP_DAILY_NEURONS
            || consumed.saturating_add(next_reserved) > ACCOUNT_FREE_DAILY_NEURONS
        {
            return WorkerOutcome::Deferred(Reason::DailyBudgetExhausted);
        }
        self.reserved = next_reserved;
        self.chunks += 1;
        WorkerOutcome::PreparedRequest(PreparedRequest {
            model_id: MODEL_ID,
            utc_day: utc_day.to_owned(),
            input_tokens,
            max_output_tokens,
            reserved_neurons: RESERVED_NEURONS,
        })
    }
    /// Auth failures require controller reauthorization; quota/rate/uncertain
    /// dispatch latch the current day. No automatic retry.
    pub fn record_failure(&mut self, failure: ProviderFailure) {
        match failure {
            ProviderFailure::Authorization => self.blocked_authorization = true,
            ProviderFailure::RateLimited
            | ProviderFailure::UsageExhausted
            | ProviderFailure::Uncertain => self.blocked_day = true,
        }
    }
    pub fn reserved_neurons(&self) -> u32 {
        self.reserved
    }
    pub fn chunks_reserved(&self) -> u32 {
        self.chunks
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    const DAY: &str = "2026-12-30";
    const TOMORROW: &str = "2026-12-31";
    fn proof(day: &str, used: Option<u32>) -> CloudflareFreeGate {
        CloudflareFreeGate {
            checked_utc_day: day.into(),
            account_plan_verified_free: true,
            model_available_free: true,
            consumed_neurons: used,
        }
    }
    #[test]
    fn exact_token_and_free_proof() {
        let mut b = WorkerBudget::default();
        let mut gate = proof(DAY, Some(0));
        gate.account_plan_verified_free = false;
        assert_eq!(
            b.prepare(DAY, &gate, Some(4000), 500),
            WorkerOutcome::Deferred(DeferredReason::MissingFreePlanOrModelProof)
        );
        gate.account_plan_verified_free = true;
        gate.model_available_free = false;
        assert_eq!(
            b.prepare(DAY, &gate, Some(4000), 500),
            WorkerOutcome::Deferred(DeferredReason::MissingFreePlanOrModelProof)
        );
        gate.model_available_free = true;
        gate.consumed_neurons = None;
        assert_eq!(
            b.prepare(DAY, &gate, Some(4000), 500),
            WorkerOutcome::Deferred(DeferredReason::MissingOrStaleUsageProof)
        );
        let gate = proof(DAY, Some(0));
        for (input, output) in [
            (None, 500),
            (Some(0), 500),
            (Some(4001), 500),
            (Some(4000), 501),
            (Some(4000), 0),
        ] {
            assert_eq!(
                b.prepare(DAY, &gate, input, output),
                WorkerOutcome::Deferred(DeferredReason::InvalidTokenBounds)
            );
        }
        assert_eq!(b.reserved_neurons(), 0);
        assert_eq!(
            b.prepare(DAY, &gate, Some(4000), 500),
            WorkerOutcome::PreparedRequest(PreparedRequest {
                model_id: MODEL_ID,
                utc_day: DAY.into(),
                input_tokens: 4000,
                max_output_tokens: 500,
                reserved_neurons: 160,
            })
        );
    }
    #[test]
    fn budget_and_days() {
        let mut b = WorkerBudget::default();
        let gate = proof(DAY, Some(0));
        for _ in 0..MAX_CHUNKS_PER_DAY {
            assert!(matches!(
                b.prepare(DAY, &gate, Some(1), 1),
                WorkerOutcome::PreparedRequest(_)
            ));
        }
        assert_eq!(b.reserved_neurons(), 960);
        assert_eq!(b.chunks_reserved(), 6);
        assert_eq!(
            b.prepare(DAY, &gate, Some(1), 1),
            WorkerOutcome::Deferred(DeferredReason::DailyBudgetExhausted)
        );
        let tomorrow = proof(TOMORROW, Some(9840));
        assert!(matches!(
            b.prepare(TOMORROW, &tomorrow, Some(1), 1),
            WorkerOutcome::PreparedRequest(_)
        ));
        assert_eq!(b.reserved_neurons(), 160);
        assert_eq!(
            b.prepare(TOMORROW, &tomorrow, Some(1), 1),
            WorkerOutcome::Deferred(DeferredReason::DailyBudgetExhausted)
        );
        assert_eq!(
            b.prepare(TOMORROW, &proof(TOMORROW, Some(9839)), Some(1), 1),
            WorkerOutcome::Deferred(DeferredReason::MissingOrStaleUsageProof)
        );
        assert_eq!(
            b.prepare(DAY, &gate, Some(1), 1),
            WorkerOutcome::Deferred(DeferredReason::InvalidOrStaleDay)
        );
        assert_eq!(
            b.prepare(TOMORROW, &gate, Some(1), 1),
            WorkerOutcome::Deferred(DeferredReason::InvalidOrStaleDay)
        );
    }
    #[test]
    fn failure_no_refund_or_retry() {
        for failure in [
            ProviderFailure::RateLimited,
            ProviderFailure::UsageExhausted,
            ProviderFailure::Uncertain,
            ProviderFailure::Authorization,
        ] {
            let mut b = WorkerBudget::default();
            assert!(matches!(
                b.prepare(DAY, &proof(DAY, Some(0)), Some(10), 10),
                WorkerOutcome::PreparedRequest(_)
            ));
            b.record_failure(failure);
            assert_eq!(
                b.prepare(DAY, &proof(DAY, Some(0)), Some(10), 10),
                WorkerOutcome::Deferred(DeferredReason::ProviderBlocked)
            );
            assert_eq!(b.reserved_neurons(), 160);
            let next = b.prepare(TOMORROW, &proof(TOMORROW, Some(0)), Some(10), 10);
            if failure == ProviderFailure::Authorization {
                assert_eq!(
                    next,
                    WorkerOutcome::Deferred(DeferredReason::ProviderBlocked)
                );
            } else {
                assert!(matches!(next, WorkerOutcome::PreparedRequest(_)));
            }
        }
    }
}
