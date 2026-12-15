use crate::logging::HEALTH;
use crate::{Result, config::Config};
use inm_core::observation::{Failure, Observation};
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering::Relaxed},
};
use std::{future::Future, pin::Pin, time::Duration};
use tokio::{
    task::{Id, JoinError, JoinSet},
    time::{Instant, sleep_until, timeout_at},
};

type Outcome = std::result::Result<Observation, Failure>;
pub type JobFuture = Pin<Box<dyn Future<Output = Outcome> + Send>>;
#[cfg(test)]
pub type Job = fn(u64, Instant) -> JobFuture;

struct Task {
    name: String,
    interval: Duration,
    deadline: Duration,
    next: Instant,
    active: Option<Id>,
    job: Arc<dyn Fn(u64, Instant) -> JobFuture + Send + Sync>,
    failed: bool,
    pending: Option<Instant>,
    counts: Counts,
    last_success: Option<Instant>,
}

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum State {
    Starting,
    Running,
    Degraded,
    Stopping,
    Stopped,
    Failed,
}

#[derive(Default, Debug)]
struct Counts {
    successful: u64,
    failed: u64,
    timed_out: u64,
    cancelled: u64,
    missed: u64,
    discarded: u64,
}

pub struct Scheduler {
    start: Instant,
    state: State,
    tasks: Vec<Task>,
    running: JoinSet<(Instant, Outcome)>,
    pub stop: Arc<AtomicBool>,
    limit: usize,
    capacity: usize,
    shutdown: Duration,
    counts: Counts,
    next_id: u64,
    cursor: usize,
    host_incomplete: bool,
    last_error: Option<Failure>,
}

impl Scheduler {
    pub fn new(c: &Config, start: Instant, host_incomplete: bool) -> Self {
        Self {
            start,
            state: State::Starting,
            tasks: vec![],
            running: JoinSet::new(),
            stop: Arc::default(),
            limit: c.max_concurrent,
            capacity: c.max_tasks,
            shutdown: c.shutdown,
            counts: Counts::default(),
            next_id: 0,
            cursor: 0,
            host_incomplete,
            last_error: None,
        }
    }

    pub fn register(
        &mut self,
        name: &str,
        interval: Duration,
        deadline: Duration,
        job: impl Fn(u64, Instant) -> JobFuture + Send + Sync + 'static,
    ) -> Result<()> {
        if self.state != State::Starting
            || name.is_empty()
            || self.tasks.iter().any(|t| t.name == name)
        {
            return Err("invalid or duplicate task registration");
        }
        if self.tasks.len() >= self.capacity {
            return Err("registration limit reached");
        }
        if !(Duration::from_secs(1)..=Duration::from_secs(3600)).contains(&interval)
            || !(Duration::from_secs(1)..=Duration::from_secs(300)).contains(&deadline)
        {
            return Err("invalid task timing");
        }
        // Golden-ratio spacing spreads equal periods without changing existing phases.
        let offset = interval.mul_f64((self.tasks.len() as f64 * 0.61803398875).fract());
        self.tasks.push(Task {
            name: name.into(),
            interval,
            deadline,
            next: Instant::now() + offset,
            active: None,
            job: Arc::new(job),
            failed: false,
            pending: None,
            counts: Counts::default(),
            last_success: None,
        });
        Ok(())
    }

    fn report(&self) {
        tracing::info!(
            component = "engine",
            event = "health",
            state = ?self.state,
            uptime_secs = self.start.elapsed().as_secs(),
            registered = self.tasks.len(),
            outstanding = self.running.len(),
            pending=self.tasks.iter().filter(|t|t.pending.is_some()).count(),
            discarded=self.counts.discarded,
            panics=HEALTH.panics.load(Relaxed),
            log_worker_lost=HEALTH.worker_lost.load(Relaxed),
            log_dropped=HEALTH.dropped.load(Relaxed),
            log_failed=HEALTH.failed.load(Relaxed),
            log_delivered=HEALTH.delivered.load(Relaxed),
            log_outstanding=HEALTH.outstanding.load(Relaxed),
            successful = self.counts.successful,
            failed = self.counts.failed,
            timed_out = self.counts.timed_out,
            missed = self.counts.missed,
            cancelled = self.counts.cancelled,
            last_error = ?self.last_error
        );
    }

    fn refresh(&mut self) {
        let degraded = self.host_incomplete || self.tasks.iter().any(|t| t.failed);
        let state = if degraded {
            State::Degraded
        } else {
            State::Running
        };
        if self.state != state {
            self.state = state;
            self.report();
        }
    }

    fn dispatch(&mut self, now: Instant) {
        if self.stop.load(Relaxed) {
            return;
        }
        // Retain only the newest due slot, even while the job is active.
        for task in &mut self.tasks {
            if now < task.next {
                continue;
            }
            let late = (now - task.next).as_nanos();
            let period = task.interval.as_nanos();
            let missed = ((late / period) as u64).saturating_add(u64::from(task.pending.is_some()));
            let due = now - Duration::from_nanos((late % period) as u64);
            task.next = due + task.interval;
            task.pending = Some(due);
            task.counts.missed = task.counts.missed.saturating_add(missed);
            self.counts.missed = self.counts.missed.saturating_add(missed);
        }
        // Rotate only on admission, never while blocked.

        let n = self.tasks.len();
        let first = self.cursor;
        for i in 0..n {
            let idx = (first + i) % n;
            let task = &mut self.tasks[idx];
            if self.running.len() >= self.limit || self.stop.load(Relaxed) {
                break;
            }
            if task.active.is_some() {
                continue;
            }
            let Some(due) = task.pending.take() else {
                continue;
            };
            self.next_id += 1;
            let id = self.next_id;
            let job = task.job.clone();
            let start = self.start;
            let admitted = Instant::now();
            let end = admitted + task.deadline;
            tracing::trace!(
                component = "scheduler",
                event = "dispatch",
                wait_ms = admitted.saturating_duration_since(due).as_millis() as u64,
                task = %task.name,
                id
            );
            let handle = self.running.spawn(async move {
                let outcome = if Instant::now() >= end {
                    Err(Failure::Timeout)
                } else {
                    // Include construction and polling in the unwind boundary.
                    // A panicked future is never polled again.
                    let mut work = std::pin::pin!(async move { job(id, start).await });
                    let isolated = std::future::poll_fn(|cx| {
                        std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                            work.as_mut().poll(cx)
                        }))
                        .unwrap_or(std::task::Poll::Ready(Err(Failure::Internal)))
                    });
                    timeout_at(end, isolated)
                        .await
                        .unwrap_or(Err(Failure::Timeout))
                };
                // Tokio polls the inner future first when both are ready.
                let completed = Instant::now();
                (
                    completed,
                    if completed >= end {
                        Err(Failure::Timeout)
                    } else {
                        outcome
                    },
                )
            });
            task.active = Some(handle.id());
            self.cursor = (idx + 1) % n;
        }
    }

    fn finish(&mut self, result: std::result::Result<(Id, (Instant, Outcome)), JoinError>) {
        let id = match &result {
            Ok((id, _)) => *id,
            Err(e) => e.id(),
        };
        let Some(task) = self.tasks.iter_mut().find(|t| t.active == Some(id)) else {
            return;
        };
        task.active = None;
        let (completed, outcome) = match result {
            Ok((_, pair)) => pair,
            Err(e) if e.is_cancelled() => {
                task.counts.cancelled += 1;
                self.counts.cancelled += 1;
                return;
            }
            Err(_) => (Instant::now(), Err(Failure::Internal)),
        };
        match outcome {
            Ok(sample) if sample.current_value().is_some() => {
                task.failed = false;
                task.last_success = Some(completed);
                task.counts.successful += 1;
                self.counts.successful += 1;
                tracing::debug!(
                    component = "scheduler",
                    event = "sample",
                    task = %task.name,
                    metric = sample.metric.as_str(),
                    observation = sample.id.0,
                    observed_at = ?sample.observed_at,
                    value = ?sample.current_value()
                );
            }
            result => {
                let err = match result {
                    Err(f) => f,
                    Ok(o) => match o.availability {
                        inm_core::observation::Availability::Failed(f) => f,
                        _ => Failure::Invalid,
                    },
                };
                if !task.failed {
                    tracing::warn!(component="scheduler",event="task_failure",task=%task.name,error=?err);
                }
                task.failed = true;
                self.last_error = Some(err);
                if err == Failure::Timeout {
                    task.counts.timed_out += 1;
                    self.counts.timed_out += 1
                } else {
                    task.counts.failed += 1;
                    self.counts.failed += 1
                }
            }
        }
    }

    async fn drain(&mut self) -> Result<()> {
        let end = Instant::now() + self.shutdown;
        self.state = State::Stopping;
        for t in &mut self.tasks {
            if t.pending.take().is_some() {
                t.counts.discarded += 1;
                self.counts.discarded += 1;
            }
        }
        self.report();
        self.running.abort_all();

        let drain = async {
            while let Some(done) = self.running.join_next_with_id().await {
                self.finish(done);
            }
        };
        if timeout_at(end, drain).await.is_err() || Instant::now() >= end {
            self.state = State::Failed;
            self.report();
            return Err("shutdown deadline exceeded");
        }
        for task in &mut self.tasks {
            task.active = None;
        }
        Ok(())
    }

    pub async fn run(
        &mut self,
        health: Duration,
        stop: impl Future<Output = Result<()>>,
    ) -> Result<()> {
        if health.is_zero() || self.tasks.is_empty() || self.state != State::Starting {
            self.state = State::Failed;
            return Err("scheduler requires registered tasks and fresh state");
        }
        tokio::pin!(stop);
        self.refresh();
        let mut report = Instant::now() + health;
        let result = loop {
            if self.stop.load(Relaxed) {
                break Ok(());
            }
            let next = self
                .tasks
                .iter()
                .map(|t| t.next)
                .min()
                .unwrap_or(report)
                .min(report);
            tokio::select! {
                biased;
                result=&mut stop =>break result,
                Some(done)=self.running.join_next_with_id(),if !self.running.is_empty()=>{
                    self.finish(done);
                    self.refresh();
                    self.dispatch(Instant::now());
                }
                _=sleep_until(next)=>{
                    let now=Instant::now();
                    if now>=report { self.report();report=now+health; }
                    self.dispatch(now);
                }
            }
        };
        self.drain().await?;
        self.state = if result.is_ok() {
            State::Stopped
        } else {
            State::Failed
        };
        self.report();
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{config, uptime};
    use tokio::time::sleep;
    const SECOND: Duration = Duration::from_secs(1);

    pub(super) fn fixture() -> Scheduler {
        let c = config::Config {
            mode: Default::default(),
            targets: vec![],
            instance: "fixture".into(),
            log_level: tracing::Level::INFO,
            max_tasks: 2,
            max_concurrent: 1,
            deadline: 10 * SECOND,
            shutdown: 10 * SECOND,
            health: 30 * SECOND,
            os_release_path: "/etc/os-release".into(),
        };
        Scheduler::new(&c, Instant::now(), false)
    }
    pub(super) fn pending(_: u64, _: Instant) -> JobFuture {
        Box::pin(std::future::pending())
    }
    fn fail_once(id: u64, start: Instant) -> JobFuture {
        if id == 1 {
            Box::pin(async { Err(Failure::Read) })
        } else {
            uptime(id, start)
        }
    }

    #[tokio::test(start_paused = true)]
    async fn registration_limits() {
        let mut s = fixture();
        assert_eq!(s.state, State::Starting);
        assert!(s.register("a", Duration::ZERO, SECOND, uptime).is_err());
        s.register("a", SECOND, SECOND, uptime).unwrap();
        assert!(s.register("a", SECOND, SECOND, uptime).is_err());
        s.register("b", SECOND, SECOND, uptime).unwrap();
        assert_ne!(s.tasks[0].next, s.tasks[1].next);
        assert!(s.register("c", SECOND, SECOND, uptime).is_err());
    }

    #[tokio::test(start_paused = true)]
    async fn missed_periods_do_not_queue_or_overlap() {
        let mut s = fixture();
        s.limit = 2;
        s.register("slow", SECOND, 10 * SECOND, pending).unwrap();
        let now = Instant::now();
        s.dispatch(now);
        s.dispatch(now + 4 * SECOND);
        assert_eq!(s.counts.missed, 3);
        assert!(s.tasks[0].pending.is_some());
        assert_eq!(s.running.len(), 1);
        assert_eq!(s.tasks[0].next, now + 5 * SECOND);
        s.drain().await.unwrap();
        assert_eq!(s.state, State::Stopping);
        assert_eq!(s.counts.cancelled, 1);
        assert!(s.running.is_empty());
    }

    #[tokio::test(start_paused = true)]
    async fn concurrency_and_shutdown() {
        let mut s = fixture();
        for name in ["a", "b"] {
            s.register(name, SECOND, 20 * SECOND, pending).unwrap();
        }
        let before = Instant::now();
        s.run(SECOND, async {
            sleep(SECOND * 3).await;
            Ok(())
        })
        .await
        .unwrap();
        assert_eq!(s.state, State::Stopped);
        assert_eq!(s.counts.cancelled, 1);
        assert_eq!(s.counts.missed + s.counts.discarded, 5);
        assert!(s.running.is_empty());
        assert!(before.elapsed() < 4 * SECOND);
    }

    #[tokio::test(start_paused = true)]
    async fn timeout_is_accounted() {
        let mut s = fixture();
        s.register("slow", 5 * SECOND, SECOND, pending).unwrap();
        s.run(SECOND, async {
            sleep(2 * SECOND).await;
            Ok(())
        })
        .await
        .unwrap();
        assert_eq!(s.counts.timed_out, 1);
        assert_eq!(s.last_error, Some(Failure::Timeout));
        assert_eq!(s.counts.successful, 0);
    }

    #[tokio::test(start_paused = true)]
    async fn failure_recovers_on_next_period() {
        let mut s = fixture();
        s.register("recover", SECOND, SECOND, fail_once).unwrap();
        s.refresh();
        assert_eq!(s.state, State::Running);
        for expected in [State::Degraded, State::Running] {
            s.dispatch(Instant::now());
            let done = s.running.join_next_with_id().await.unwrap();
            s.finish(done);
            s.refresh();
            assert_eq!(s.state, expected);
            sleep(SECOND).await;
        }
        assert_eq!(s.counts.failed, 1);
        assert_eq!(s.counts.successful, 1);
    }

    #[tokio::test(start_paused = true)]
    async fn periodic_execution() {
        let mut s = fixture();
        s.register("uptime", SECOND, SECOND, uptime).unwrap();
        s.run(SECOND, async {
            sleep(Duration::from_millis(2500)).await;
            Ok(())
        })
        .await
        .unwrap();
        assert_eq!(s.counts.successful, 3);
        assert_eq!(s.counts.missed, 0);
    }

    #[tokio::test(start_paused = true)]
    async fn stop_error_is_fatal() {
        let mut s = fixture();
        s.register("uptime", SECOND, SECOND, uptime).unwrap();
        assert!(
            s.run(SECOND, async { Err("signal failure") })
                .await
                .is_err()
        );
        assert_eq!(s.state, State::Failed);
        assert!(s.running.is_empty());
    }

    #[tokio::test(start_paused = true)]
    async fn stale_sample_is_not_success() {
        fn stale(id: u64, start: Instant) -> JobFuture {
            Box::pin(async move {
                let mut o = uptime(id, start).await?;
                o.freshness = inm_core::observation::Freshness::Stale;
                Ok(o)
            })
        }
        let mut s = fixture();
        s.register("stale", SECOND, SECOND, stale).unwrap();
        s.run(SECOND, async {
            sleep(Duration::from_millis(100)).await;
            Ok(())
        })
        .await
        .unwrap();
        assert_eq!(s.counts.successful, 0);
        assert_eq!(s.counts.failed, 1);
        assert_eq!(s.last_error, Some(Failure::Invalid));
    }

    #[tokio::test(start_paused = true)]
    async fn saturated_slot_does_not_accumulate_backlog() {
        let mut s = fixture();
        for name in ["a", "b"] {
            s.register(name, SECOND, SECOND, uptime).unwrap();
        }
        let now = Instant::now();
        for t in &mut s.tasks {
            t.next = now;
        }
        for index in 0..2 {
            s.dispatch(Instant::now());
            assert_eq!(s.running.len(), 1);
            assert!(s.tasks[index].active.is_some());
            let done = s.running.join_next_with_id().await.unwrap();
            s.finish(done);
            sleep(SECOND).await;
        }
        assert_eq!(s.counts.missed, 1);
        assert_eq!(s.tasks.iter().filter(|t| t.pending.is_some()).count(), 1);
        assert_eq!(s.counts.successful, 2);
    }
}

#[cfg(test)]
mod regression {
    use super::tests::{fixture, pending};
    use super::*;
    use crate::uptime;
    use std::sync::atomic::AtomicUsize;
    use tokio::time::{advance, sleep};
    const S: Duration = Duration::from_secs(1);

    fn slow(id: u64, start: Instant) -> JobFuture {
        Box::pin(async move {
            sleep(Duration::from_millis(750)).await;
            uptime(id, start).await
        })
    }

    fn reconcile(s: &Scheduler, due: u64) {
        let c = &s.counts;
        assert_eq!(
            s.next_id,
            c.successful + c.failed + c.timed_out + c.cancelled
        );
        assert_eq!(due, s.next_id + c.missed + c.discarded);
        assert!(s.running.is_empty());
        assert!(
            s.tasks
                .iter()
                .all(|t| t.pending.is_none() && t.active.is_none())
        );
        let mut totals = [0; 6];
        for t in &s.tasks {
            let c = &t.counts;
            for (sum, n) in totals.iter_mut().zip([
                c.successful,
                c.failed,
                c.timed_out,
                c.cancelled,
                c.missed,
                c.discarded,
            ]) {
                *sum += n;
            }
        }
        assert_eq!(
            totals,
            [
                c.successful,
                c.failed,
                c.timed_out,
                c.cancelled,
                c.missed,
                c.discarded
            ]
        );
    }

    #[tokio::test(start_paused = true)]
    async fn staggered_600_seconds() {
        let mut s = fixture();
        s.register("a", S, 2 * S, slow).unwrap();
        s.register("b", S, 2 * S, uptime).unwrap();
        let offset = s.tasks[1].next - s.start;
        assert_eq!(offset.as_millis(), 618);
        s.run(30 * S, async {
            sleep(600 * S).await;
            Ok(())
        })
        .await
        .unwrap();
        for t in &s.tasks {
            assert_eq!(t.counts.successful, 600);
            assert_eq!(
                t.last_success.unwrap() - s.start,
                599 * S + Duration::from_millis(750)
            );
        }
        reconcile(&s, 1200);
        println!(
            "staggered: 600 each, final B wait {:?}, {:?}",
            s.tasks[1].last_success.unwrap() - s.start - 599 * S - offset,
            s.counts
        );
    }

    #[tokio::test(start_paused = true)]
    async fn round_robin_ties_and_sustained_pressure() {
        let mut s = fixture();
        s.capacity = 4;
        for name in ["a", "b", "c", "d"] {
            s.register(name, S, S, slow).unwrap();
        }
        for t in &mut s.tasks {
            t.next = s.start;
        }
        s.run(S, async {
            sleep(300 * S + Duration::from_millis(1)).await;
            Ok(())
        })
        .await
        .unwrap();
        for t in &s.tasks {
            assert_eq!(t.counts.successful, 100);
        }
        reconcile(&s, 1204);
        println!("ties: 100 each {:?}", s.counts);
    }

    #[tokio::test(start_paused = true)]
    async fn different_periods_reconsidered_on_completion() {
        let mut s = fixture();
        s.register("slow", S, S, slow).unwrap();
        s.register("quick", 2 * S, S, uptime).unwrap();
        s.run(S, async {
            sleep(10 * S).await;
            Ok(())
        })
        .await
        .unwrap();
        assert_eq!(s.tasks[0].counts.successful, 10);
        assert_eq!(s.tasks[1].counts.successful, 5);
        assert_eq!(
            s.tasks[1].last_success.unwrap() - s.start,
            Duration::from_millis(9750)
        );
        reconcile(&s, 15);
    }

    #[tokio::test(start_paused = true)]
    async fn maximum_saturation() {
        static ACTIVE: AtomicUsize = AtomicUsize::new(0);
        static PEAK: AtomicUsize = AtomicUsize::new(0);
        struct Guard;
        impl Drop for Guard {
            fn drop(&mut self) {
                ACTIVE.fetch_sub(1, Relaxed);
            }
        }
        fn busy(id: u64, start: Instant) -> JobFuture {
            Box::pin(async move {
                let _guard = Guard;
                PEAK.fetch_max(ACTIVE.fetch_add(1, Relaxed) + 1, Relaxed);
                sleep(Duration::from_millis(223)).await;
                uptime(id, start).await
            })
        }
        let mut s = fixture();
        s.capacity = 256;
        s.limit = 16;
        for i in 0..256 {
            s.register(
                Box::leak(format!("fixture-{i}").into_boxed_str()),
                S,
                S,
                busy,
            )
            .unwrap();
        }
        assert!(s.register("257", S, S, busy).is_err());
        s.run(S, async {
            sleep(60 * S).await;
            Ok(())
        })
        .await
        .unwrap();
        assert_eq!(ACTIVE.load(Relaxed), 0);
        assert_eq!(PEAK.load(Relaxed), 16);
        assert!(s.tasks.iter().all(|t| t.counts.successful > 0));
        reconcile(&s, 15360);
        println!(
            "max concurrency {} admissions {} {:?}",
            PEAK.load(Relaxed),
            s.next_id,
            s.counts
        );
    }
    #[tokio::test(start_paused = true)]
    async fn jump_and_stop_with_pending() {
        let mut s = fixture();
        s.register("pending", S, 10 * S, pending).unwrap();
        s.dispatch(s.start);
        s.dispatch(s.start + 86400 * S);
        assert_eq!(s.counts.missed, 86399);
        assert_eq!(s.tasks[0].next, s.start + 86401 * S);
        assert_eq!(s.next_id, 1);
        s.drain().await.unwrap();
        assert_eq!((s.counts.cancelled, s.counts.discarded), (1, 1));
        reconcile(&s, 86401);
    }
    #[tokio::test(start_paused = true)]
    async fn stop_prevents_admission() {
        let mut s = fixture();
        s.register("quick", S, S, uptime).unwrap();
        s.stop.store(true, Relaxed);
        s.dispatch(s.start);
        s.run(S, std::future::pending()).await.unwrap();
        reconcile(&s, 0);
    }

    fn late(id: u64, start: Instant) -> JobFuture {
        Box::pin(async move {
            sleep(2 * S).await;
            uptime(id, start).await
        })
    }
    fn late_error(_: u64, _: Instant) -> JobFuture {
        Box::pin(async {
            sleep(2 * S).await;
            Err(Failure::Read)
        })
    }

    #[tokio::test(start_paused = true)]
    async fn deadline_boundary_and_delayed_wakeup() {
        for (job, delay, timeout) in [
            (slow as Job, Duration::from_millis(999), 0),
            (slow, S, 1),
            (slow, S + Duration::from_millis(1), 1),
            (late, 3 * S, 1),
            (late_error, 3 * S, 1),
        ] {
            let mut s = fixture();
            s.register("deadline", 4 * S, S, job).unwrap();
            s.dispatch(s.start);
            tokio::task::yield_now().await;
            advance(delay).await;
            let done = s.running.join_next_with_id().await.unwrap();
            assert_eq!(done.as_ref().unwrap().1.0 - s.start, delay);
            s.finish(done);
            assert_eq!(
                (s.counts.timed_out, s.counts.successful, s.counts.failed),
                (timeout, 1 - timeout, 0)
            );
            reconcile(&s, 1);
            println!("delay {delay:?} {:?}", s.counts);
        }
    }
    #[tokio::test(start_paused = true)]
    async fn cancellation_and_unjoined_completion() {
        for (job, success) in [(pending as Job, 0), (uptime, 1)] {
            let mut s = fixture();
            s.register("drain", S, S, job).unwrap();
            s.dispatch(s.start);
            tokio::task::yield_now().await;
            advance(Duration::from_millis(if success == 1 { 1100 } else { 999 })).await;
            assert_eq!(s.running.len(), 1);
            s.drain().await.unwrap();
            assert_eq!(s.counts.successful, success);
            assert_eq!(s.counts.cancelled, 1 - success);
            if success == 1 {
                assert_eq!(s.tasks[0].last_success, Some(s.start));
            }
            reconcile(&s, 1);
        }
    }

    #[tokio::test(start_paused = true)]
    async fn panic_completion_deadline() {
        fn exploding(_: u64, _: Instant) -> JobFuture {
            Box::pin(async {
                sleep(Duration::from_millis(750)).await;
                panic!("fixture")
            })
        }
        fn construction(_: u64, _: Instant) -> JobFuture {
            panic!("fixture")
        }
        for (job, ms) in [
            (construction as Job, 0),
            (exploding, 999),
            (exploding, 1000),
            (exploding, 1001),
        ] {
            let mut s = fixture();
            s.register("panic", 4 * S, S, job).unwrap();
            s.dispatch(s.start);
            tokio::task::yield_now().await;
            advance(Duration::from_millis(ms)).await;
            let done = s.running.join_next_with_id().await.unwrap();
            assert_eq!(
                done.as_ref().unwrap().1.0 - s.start,
                Duration::from_millis(ms)
            );
            s.finish(done);
            let late = u64::from(ms >= 1000);
            assert_eq!((s.counts.failed, s.counts.timed_out), (1 - late, late));
            reconcile(&s, 1);
        }
    }
}

#[cfg(test)]
mod combined {
    use super::*;
    use crate::{logging, support::*};
    use std::{env, io::Write, process::Command};

    #[test]
    fn panic_with_full_stderr() {
        const CHILD: &str = "INM_PANIC_TEST_CHILD";
        if env::var_os(CHILD).is_none() {
            let blocked = Temp::new();
            let (_undrained, mut filler, stderr) = blocked.pipe();
            fill(&mut filler);
            let handshake = Temp::new();
            let (mut reader, _writer, stdout) = handshake.pipe();
            let mut child = Service::spawn(
                Command::new(env::current_exe().unwrap())
                    .args([
                        "--exact",
                        "scheduler::combined::panic_with_full_stderr",
                        "--nocapture",
                    ])
                    .env_clear()
                    .env(CHILD, "1")
                    .stderr(stderr)
                    .stdout(stdout),
            );
            read_until(&mut reader, "panic-accounted");
            let start = Instant::now();
            stop(&mut child, "-TERM");
            println!("blocked panic shutdown {:?}", start.elapsed());
            return;
        }

        // Change global state only inside the isolated child.
        logging::install_panic_policy();
        let (mut sink, worker) = logging::start().unwrap();
        sink.write_all(b"blocked").unwrap();
        fn panic_job(_: u64, _: Instant) -> JobFuture {
            Box::pin(async { panic!("fixture") })
        }
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_time()
            .build()
            .unwrap();
        rt.block_on(async {
            let mut s = tests::fixture();
            s.shutdown = Duration::from_secs(1);
            let stop = s.stop.clone();
            signal_hook::flag::register(signal_hook::consts::SIGTERM, stop.clone()).unwrap();
            s.register("panic", Duration::from_secs(60), s.shutdown, panic_job)
                .unwrap();
            s.dispatch(Instant::now());
            let result = s.running.join_next_with_id().await.unwrap();
            s.finish(result);
            assert_eq!(s.counts.failed, 1);
            assert_eq!(s.last_error, Some(Failure::Internal));
            assert_eq!(HEALTH.panics.load(Relaxed), 1);
            assert_eq!(HEALTH.outstanding.load(Relaxed), 1);
            println!("panic-accounted");
            s.run(Duration::from_secs(1), crate::wait_for_stop(stop))
                .await
                .unwrap();
            assert_eq!(s.state, State::Stopped);
        });
        drop(sink);
        logging::finish(worker);
    }
}
