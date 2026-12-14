use crate::{Result, config::Config};
use inm_core::observation::{Failure, Observation};
use std::{future::Future, pin::Pin, time::Duration};
use tokio::{
    task::{Id, JoinError, JoinSet},
    time::{Instant, sleep_until, timeout, timeout_at},
};

type Outcome = std::result::Result<Observation, Failure>;
pub type JobFuture = Pin<Box<dyn Future<Output = Outcome> + Send>>;
pub type Job = fn(u64, Instant) -> JobFuture;

struct Task {
    name: &'static str,
    interval: Duration,
    deadline: Duration,
    next: Instant,
    active: Option<Id>,
    job: Job,
    failed: bool,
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
}

pub struct Scheduler {
    start: Instant,
    state: State,
    tasks: Vec<Task>,
    running: JoinSet<Outcome>,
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
        name: &'static str,
        interval: Duration,
        deadline: Duration,
        job: Job,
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
            name,
            interval,
            deadline,
            next: Instant::now() + offset,
            active: None,
            job,
            failed: false,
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
            running = self.running.len(),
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
        let n = self.tasks.len();
        let first = self.cursor;
        for i in 0..n {
            let idx = (first + i) % n;
            let task = &mut self.tasks[idx];
            if now < task.next {
                continue;
            }
            // Advance directly to the next grid point without replaying a backlog.
            let late = now - task.next;
            let skipped = (late.as_nanos() / task.interval.as_nanos()) as u64;
            let remainder = (late.as_nanos() % task.interval.as_nanos()) as u64;
            task.next = now + (task.interval - Duration::from_nanos(remainder));
            self.counts.missed = self.counts.missed.saturating_add(skipped);
            if task.active.is_some() || self.running.len() >= self.limit {
                self.counts.missed = self.counts.missed.saturating_add(1);
                continue;
            }
            self.next_id += 1;
            let id = self.next_id;
            let job = task.job;
            let start = self.start;
            let end = now + task.deadline;
            tracing::trace!(
                component = "scheduler",
                event = "dispatch",
                task = task.name,
                id
            );
            let handle = self.running.spawn(async move {
                if Instant::now() >= end {
                    return Err(Failure::Timeout);
                }
                timeout_at(end, job(id, start))
                    .await
                    .unwrap_or(Err(Failure::Timeout))
            });
            task.active = Some(handle.id());
            self.cursor = (idx + 1) % n;
        }
    }

    fn finish(&mut self, result: std::result::Result<(Id, Outcome), JoinError>) {
        let (id, outcome) = match result {
            Ok(pair) => pair,
            Err(e) if e.is_cancelled() => {
                self.counts.cancelled += 1;
                return;
            }
            Err(e) => (e.id(), Err(Failure::Internal)),
        };
        let Some(task) = self.tasks.iter_mut().find(|t| t.active == Some(id)) else {
            return;
        };
        task.active = None;
        match outcome {
            Ok(sample) if sample.current_value().is_some() => {
                task.failed = false;
                self.counts.successful += 1;
                tracing::debug!(
                    component = "scheduler",
                    event = "sample",
                    task = task.name,
                    metric = sample.metric.0,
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
                    tracing::warn!(component="scheduler",event="task_failure",task=task.name,error=?err);
                }
                task.failed = true;
                self.last_error = Some(err);
                if err == Failure::Timeout {
                    self.counts.timed_out += 1
                } else {
                    self.counts.failed += 1
                }
            }
        }
    }

    async fn drain(&mut self) -> Result<()> {
        self.state = State::Stopping;
        self.report();
        self.running.abort_all();
        let shutdown = self.shutdown;
        let drain = async {
            while let Some(done) = self.running.join_next_with_id().await {
                self.finish(done);
            }
        };
        if timeout(shutdown, drain).await.is_err() {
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

    fn fixture() -> Scheduler {
        let mut c = config::load(&[]).unwrap();
        c.max_tasks = 2;
        c.max_concurrent = 1;
        Scheduler::new(&c, Instant::now(), false)
    }
    fn pending(_: u64, _: Instant) -> JobFuture {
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
        assert_eq!(s.counts.missed, 4);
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
        assert!(s.counts.missed >= 4);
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
        assert_eq!(s.counts.missed, 2);
        assert_eq!(s.counts.successful, 2);
    }
}
