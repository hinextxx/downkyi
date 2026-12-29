//! A task's tracks share one connection budget, rate estimator and byte allowance.
use crate::{Error, Result};
use std::{
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};
use tokio::sync::Notify;
use tokio_util::sync::CancellationToken;

const MIB: u64 = 1024 * 1024;
const SAMPLE: Duration = Duration::from_millis(500);

#[derive(Default)]
struct Bucket {
    rate: u64,
    credit: f64,
    last: Option<Instant>,
}

impl Bucket {
    fn replenish(&mut self, kib: u32, now: Instant) {
        let rate = u64::from(kib) * 1024;
        if self.rate != rate {
            self.rate = rate;
            self.credit = 0.0;
        } else if let Some(last) = self.last {
            // Bursting is bounded even after a long pause or network stall.
            self.credit = (self.credit + now.duration_since(last).as_secs_f64() * rate as f64)
                .min(rate as f64 / 10.0);
        }
        self.last = Some(now);
    }

    fn wait(&self, bytes: u64) -> f64 {
        if self.rate == 0 {
            0.0
        } else {
            (bytes as f64 - self.credit) / self.rate as f64
        }
    }
}

#[derive(Default)]
struct Limits {
    global: Bucket,
    task_kib: u32,
}

#[derive(Default)]
pub struct Bandwidth(Mutex<Limits>);

impl Bandwidth {
    pub fn set(&self, global_kib: u32, task_kib: u32) {
        let mut limits = self.0.lock().unwrap();
        limits.global.replenish(global_kib, Instant::now());
        limits.task_kib = task_kib;
    }

    // Debit both budgets atomically. Don't reserve bandwidth for sleeping readers.
    fn grant(&self, task: &Mutex<Bucket>, remaining: u64) -> (u64, f64) {
        let mut limits = self.0.lock().unwrap();
        if limits.global.rate == 0 && limits.task_kib == 0 {
            return (remaining, 0.0);
        }
        let now = Instant::now();
        let mut task = task.lock().unwrap();
        let global_kib = (limits.global.rate / 1024) as u32;
        limits.global.replenish(global_kib, now);
        task.replenish(limits.task_kib, now);
        let mut bytes = remaining.min(64 * 1024);
        for rate in [limits.global.rate, task.rate] {
            if rate > 0 {
                bytes = bytes.min(rate / 20);
            }
        }
        let delay = limits.global.wait(bytes).max(task.wait(bytes));
        if delay > 0.0 {
            return (0, delay);
        }
        if task.rate > 0 {
            task.credit -= bytes as f64;
        }
        if limits.global.rate > 0 {
            limits.global.credit -= bytes as f64;
        }
        (bytes, 0.0)
    }
}

struct State {
    active: usize,
    limit: usize,
    previous: f64,
    speed: f64,
    sampling: Instant,
    idle_since: Instant,
    sampled: u64,
    cooldown: Instant,
    increased: bool,
    tracks: Vec<(u64, u64)>,
    last_ui: Instant,
}

pub struct Flow {
    bandwidth: Arc<Bandwidth>,
    task: Mutex<Bucket>,
    state: Mutex<State>,
    changed: Notify,
    pub maximum: usize,
    report: Box<dyn Fn(u64, u64, u64) + Sync + Send>,
}

pub(crate) struct Permit<'a>(&'a Flow);
impl Drop for Permit<'_> {
    fn drop(&mut self) {
        let mut state = self.0.state.lock().unwrap();
        state.active -= 1;
        if state.active == 0 {
            state.idle_since = Instant::now();
        }
        drop(state);
        self.0.changed.notify_waiters();
    }
}

impl Flow {
    pub fn new(
        bandwidth: Arc<Bandwidth>,
        maximum: u32,
        tracks: Vec<(u64, u64)>,
        report: impl Fn(u64, u64, u64) + Send + Sync + 'static,
    ) -> Self {
        let maximum = maximum.clamp(1, 16) as usize;
        let now = Instant::now();
        Self {
            maximum,
            bandwidth,
            task: Mutex::default(),
            changed: Notify::new(),
            report: Box::new(report),
            state: Mutex::new(State {
                active: 0,
                limit: maximum.min(2),
                previous: 0.0,
                speed: 0.0,
                sampling: now,
                idle_since: now,
                sampled: 0,
                cooldown: now,
                increased: false,
                tracks,
                last_ui: now,
            }),
        }
    }

    pub(crate) fn try_acquire(&self) -> Option<Permit<'_>> {
        let mut s = self.state.lock().unwrap();
        if s.active >= s.limit {
            return None;
        }
        if s.active == 0 && s.idle_since.elapsed() >= SAMPLE {
            s.speed = 0.0;
            s.previous = 0.0;
            s.increased = false;
            s.sampling = Instant::now();
            s.sampled = 0;
        }
        s.active += 1;
        Some(Permit(self))
    }

    pub(crate) async fn acquire(&self, cancel: &CancellationToken) -> Result<Permit<'_>> {
        loop {
            let notified = self.changed.notified();
            if cancel.is_cancelled() {
                return Err(Error::Cancelled);
            }
            if let Some(permit) = self.try_acquire() {
                return Ok(permit);
            }
            tokio::select! { _ = cancel.cancelled() => return Err(Error::Cancelled), _ = notified => {} }
        }
    }

    pub(crate) async fn pace(&self, bytes: usize, cancel: &CancellationToken) -> Result<()> {
        let mut todo = bytes as u64;
        while todo > 0 {
            if cancel.is_cancelled() {
                return Err(Error::Cancelled);
            }
            let (grant, delay) = self.bandwidth.grant(&self.task, todo);
            todo -= grant;
            if delay > 0.0 {
                tokio::select! {
                    _ = cancel.cancelled() => return Err(Error::Cancelled),
                    _ = tokio::time::sleep(Duration::from_secs_f64(delay)) => {},
                }
            }
        }
        Ok(())
    }

    pub(crate) fn backoff(&self) {
        let mut s = self.state.lock().unwrap();
        s.limit = (s.limit / 2).max(1);
        s.cooldown = Instant::now() + Duration::from_secs(4);
        s.increased = false;
        s.previous = 0.0;
    }

    pub(crate) fn segment(&self, total: u64) -> u64 {
        let s = self.state.lock().unwrap();
        // Aim for ~1.5 seconds per connection. Keep even the largest ledger bounded.
        let target = if s.speed > 0.0 {
            (1.5 * s.speed / s.limit as f64) as u64
        } else {
            MIB
        };
        let floor = (MIB / 4).max(total.div_ceil(16_384));
        target.clamp(floor, 64 * MIB).next_multiple_of(64 * 1024)
    }

    pub(crate) fn begin(&self, index: usize, received: u64, total: u64) {
        let mut s = self.state.lock().unwrap();
        s.tracks[index] = (received, total);
        self.publish(&mut s);
    }

    pub(crate) fn advance(&self, index: usize, bytes: usize) {
        let mut s = self.state.lock().unwrap();
        s.tracks[index].0 += bytes as u64;
        s.sampled += bytes as u64;
        let elapsed = s.sampling.elapsed();
        if elapsed >= SAMPLE {
            let rate = s.sampled as f64 / elapsed.as_secs_f64();
            s.speed = if s.speed == 0.0 {
                rate
            } else {
                0.65 * s.speed + 0.35 * rate
            };
            let now = Instant::now();
            if now >= s.cooldown && s.active >= s.limit {
                let before = s.limit;
                if rate < s.previous * 0.7 {
                    s.limit = (before / 2).max(1);
                } else if s.increased && rate < s.previous * 1.08 {
                    s.limit = before.saturating_sub(1).max(1);
                } else {
                    s.limit = (before + 1).min(self.maximum);
                }
                s.increased = s.limit > before;
                s.cooldown = now + Duration::from_secs(if s.increased { 1 } else { 3 });
                s.previous = rate;
                if s.increased {
                    self.changed.notify_waiters();
                }
            }
            s.sampling = now;
            s.sampled = 0;
        }
        if s.last_ui.elapsed() >= Duration::from_millis(150)
            || s.tracks[index].0 == s.tracks[index].1
        {
            self.publish(&mut s);
        }
    }

    fn publish(&self, s: &mut State) {
        let received = s.tracks.iter().map(|t| t.0).sum();
        let total = if s.tracks.iter().all(|t| t.1 != 0) {
            s.tracks.iter().map(|t| t.1).sum()
        } else {
            0
        };
        (self.report)(received, total, s.speed as u64);
        s.last_ui = Instant::now();
    }
}
