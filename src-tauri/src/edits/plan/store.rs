//! Plans held by id until they are applied or discarded (ADR 0015): a few at a time, each for a limited time,
//! and none after the window closes. The page only ever names a plan; it never sends what to write.

use std::sync::Mutex;
use std::time::{Duration, Instant};

use super::{Landing, Plan};
use crate::error::{AppError, AppResult};
use crate::lock::MutexExt;

/// Plans held at once; holding another drops the oldest.
pub const MAX_PLANS: usize = 8;
/// How long a plan waits to be applied.
pub const PLAN_LIFETIME: Duration = Duration::from_secs(30 * 60);

struct Held {
    id: String,
    plan: Plan,
    landing: Option<Landing>,
    made: Instant,
}

#[derive(Default)]
pub struct Plans {
    held: Mutex<Vec<Held>>,
}

impl Plans {
    /// Holds `plan` made at `now`; its id.
    pub fn hold(&self, plan: Plan, now: Instant) -> String {
        self.hold_landing(plan, None, now)
    }

    /// Holds `plan` with where its result shows once applied (`landing`); its id.
    pub fn hold_landing(&self, plan: Plan, landing: Option<Landing>, now: Instant) -> String {
        let id = uuid::Uuid::new_v4().to_string();
        let mut held = self.held.lock_unpoisoned();
        held.retain(|entry| !expired(entry, now));
        if held.len() >= MAX_PLANS {
            held.remove(0);
        }
        held.push(Held {
            id: id.clone(),
            plan,
            landing,
            made: now,
        });
        id
    }

    /// Takes the plan `id` out to apply it; `not_found` when it was never made, discarded, dropped or expired.
    pub fn take(&self, id: &str, now: Instant) -> AppResult<Plan> {
        self.take_landing(id, now).map(|(plan, _)| plan)
    }

    /// Like `take`, with the plan's landing.
    pub fn take_landing(&self, id: &str, now: Instant) -> AppResult<(Plan, Option<Landing>)> {
        let mut held = self.held.lock_unpoisoned();
        held.retain(|entry| !expired(entry, now));
        let at = held
            .iter()
            .position(|entry| entry.id == id)
            .ok_or_else(|| {
                AppError::NotFound("This change is no longer waiting; save it again".into())
            })?;
        let entry = held.remove(at);
        Ok((entry.plan, entry.landing))
    }

    pub fn discard(&self, id: &str) {
        self.held.lock_unpoisoned().retain(|entry| entry.id != id);
    }

    /// Drops every plan, when the window closes.
    pub fn clear(&self) {
        self.held.lock_unpoisoned().clear();
    }
}

fn expired(entry: &Held, now: Instant) -> bool {
    now.saturating_duration_since(entry.made) >= PLAN_LIFETIME
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;
    use crate::error::ErrorKind;

    fn plan(summary: &str) -> Plan {
        Plan {
            summary: summary.into(),
            files: Vec::new(),
            cost: None,
        }
    }

    fn not_found(result: AppResult<Plan>) -> bool {
        matches!(result, Err(e) if e.kind() == ErrorKind::NotFound)
    }

    #[test]
    fn a_held_plan_is_taken_by_its_id() {
        let plans = Plans::default();
        let now = Instant::now();

        let id = plans.hold(plan("Save Release notes"), now);

        assert_eq!(plans.take(&id, now).unwrap(), plan("Save Release notes"));
    }

    #[test]
    fn every_held_plan_gets_its_own_id() {
        let plans = Plans::default();
        let now = Instant::now();

        let first = plans.hold(plan("one"), now);
        let second = plans.hold(plan("two"), now);

        assert_ne!(first, second);
        assert_eq!(plans.take(&second, now).unwrap(), plan("two"));
        assert_eq!(plans.take(&first, now).unwrap(), plan("one"));
    }

    #[test]
    fn taking_removes_the_plan_so_it_cannot_be_applied_twice() {
        let plans = Plans::default();
        let now = Instant::now();
        let id = plans.hold(plan("one"), now);

        plans.take(&id, now).unwrap();

        assert!(not_found(plans.take(&id, now)));
    }

    #[test]
    fn an_unknown_id_is_not_found() {
        let plans = Plans::default();
        let now = Instant::now();
        plans.hold(plan("one"), now);

        assert!(not_found(plans.take("no-such-plan", now)));
        assert!(not_found(plans.take("", now)));
    }

    #[test]
    fn a_plan_expires_after_its_lifetime() {
        let plans = Plans::default();
        let start = Instant::now();
        let just_before = plans.hold(plan("a"), start);
        let at_the_limit = plans.hold(plan("b"), start);

        let almost = start + PLAN_LIFETIME - Duration::from_secs(1);
        assert_eq!(plans.take(&just_before, almost).unwrap(), plan("a"));
        assert!(not_found(plans.take(&at_the_limit, start + PLAN_LIFETIME)));
    }

    #[test]
    fn the_lifetime_runs_from_when_each_plan_was_made() {
        let plans = Plans::default();
        let start = Instant::now();
        let early = plans.hold(plan("early"), start);
        let later = start + Duration::from_secs(10 * 60);
        let late = plans.hold(plan("late"), later);

        let check = start + PLAN_LIFETIME;

        assert!(not_found(plans.take(&early, check)));
        assert_eq!(plans.take(&late, check).unwrap(), plan("late"));
    }

    #[test]
    fn holding_more_than_the_limit_drops_the_oldest_plan() {
        let plans = Plans::default();
        let now = Instant::now();
        let ids: Vec<String> = (0..=MAX_PLANS)
            .map(|at| plans.hold(plan(&format!("plan {at}")), now))
            .collect();

        assert!(not_found(plans.take(&ids[0], now)));
        for (at, id) in ids.iter().enumerate().skip(1) {
            assert_eq!(
                plans.take(id, now).unwrap(),
                plan(&format!("plan {at}")),
                "{at}"
            );
        }
    }

    #[test]
    fn holding_exactly_the_limit_keeps_every_plan() {
        let plans = Plans::default();
        let now = Instant::now();
        let ids: Vec<String> = (0..MAX_PLANS)
            .map(|at| plans.hold(plan(&format!("plan {at}")), now))
            .collect();

        for (at, id) in ids.iter().enumerate() {
            assert_eq!(
                plans.take(id, now).unwrap(),
                plan(&format!("plan {at}")),
                "{at}"
            );
        }
    }

    #[test]
    fn expired_plans_do_not_count_towards_the_limit() {
        let plans = Plans::default();
        let start = Instant::now();
        for at in 0..MAX_PLANS {
            plans.hold(plan(&format!("old {at}")), start);
        }
        let later = start + PLAN_LIFETIME;

        let kept: Vec<String> = (0..MAX_PLANS)
            .map(|at| plans.hold(plan(&format!("new {at}")), later))
            .collect();

        for (at, id) in kept.iter().enumerate() {
            assert_eq!(
                plans.take(id, later).unwrap(),
                plan(&format!("new {at}")),
                "{at}"
            );
        }
    }

    #[test]
    fn discarding_drops_only_that_plan() {
        let plans = Plans::default();
        let now = Instant::now();
        let dropped = plans.hold(plan("dropped"), now);
        let kept = plans.hold(plan("kept"), now);

        plans.discard(&dropped);

        assert!(not_found(plans.take(&dropped, now)));
        assert_eq!(plans.take(&kept, now).unwrap(), plan("kept"));
    }

    #[test]
    fn discarding_an_unknown_id_changes_nothing() {
        let plans = Plans::default();
        let now = Instant::now();
        let kept = plans.hold(plan("kept"), now);

        plans.discard("no-such-plan");

        assert_eq!(plans.take(&kept, now).unwrap(), plan("kept"));
    }

    #[test]
    fn clearing_drops_every_plan() {
        let plans = Plans::default();
        let now = Instant::now();
        let ids = [plans.hold(plan("one"), now), plans.hold(plan("two"), now)];

        plans.clear();

        for id in &ids {
            assert!(not_found(plans.take(id, now)), "{id}");
        }
    }

    fn landing(label: &str) -> Landing {
        Landing {
            path: PathBuf::from("/w/home/.claude/skills/deploy/SKILL.md"),
            profile: PathBuf::from("/w/home/.claude"),
            project: Some(PathBuf::from("/w/app")),
            label: label.into(),
            in_current: false,
            message: format!("Moved to {label}"),
        }
    }

    #[test]
    fn a_plan_held_with_a_landing_is_taken_with_it() {
        let plans = Plans::default();
        let now = Instant::now();
        let id = plans.hold_landing(plan("Move"), Some(landing("User · Work")), now);

        let (taken, taken_landing) = plans.take_landing(&id, now).unwrap();

        assert_eq!(taken, plan("Move"));
        assert_eq!(taken_landing, Some(landing("User · Work")));
    }

    #[test]
    fn a_plan_held_without_a_landing_is_taken_without_one() {
        let plans = Plans::default();
        let now = Instant::now();
        let plain = plans.hold(plan("Save"), now);
        let explicit = plans.hold_landing(plan("Move"), None, now);

        assert_eq!(plans.take_landing(&plain, now).unwrap().1, None);
        assert_eq!(plans.take_landing(&explicit, now).unwrap().1, None);
    }

    #[test]
    fn a_plan_with_a_landing_can_be_taken_by_take_and_only_once() {
        let plans = Plans::default();
        let now = Instant::now();
        let id = plans.hold_landing(plan("Move"), Some(landing("User · Work")), now);

        assert_eq!(plans.take(&id, now).unwrap(), plan("Move"));
        assert!(plans.take_landing(&id, now).is_err());
    }

    #[test]
    fn a_landing_follows_its_own_plan_and_expires_with_it() {
        let plans = Plans::default();
        let start = Instant::now();
        let first = plans.hold_landing(plan("one"), Some(landing("One")), start);
        let second = plans.hold_landing(plan("two"), Some(landing("Two")), start);

        assert_eq!(
            plans.take_landing(&second, start).unwrap().1,
            Some(landing("Two"))
        );
        let expired = plans.take_landing(&first, start + PLAN_LIFETIME);
        assert!(matches!(expired, Err(e) if e.kind() == ErrorKind::NotFound));
    }

    #[test]
    fn plans_held_after_clearing_work_as_before() {
        let plans = Plans::default();
        let now = Instant::now();
        plans.hold(plan("one"), now);
        plans.clear();

        let id = plans.hold(plan("two"), now);

        assert_eq!(plans.take(&id, now).unwrap(), plan("two"));
    }
}
