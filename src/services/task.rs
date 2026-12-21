use std::sync::{
    atomic::{AtomicBool, Ordering},
    mpsc::{self, Sender, SyncSender, TrySendError},
    Arc, Mutex,
};

pub type TaskId = u64;

/// Maximum number of jobs waiting for a free worker.
pub const MAX_PENDING_JOBS: usize = 64;

#[derive(Debug, Clone, PartialEq)]
pub enum TaskState {
    Queued,
    Running { progress: f32 },
    Completed,
    Cancelled,
    Failed(String),
}

#[derive(Debug, Clone, PartialEq)]
pub struct TaskSnapshot {
    pub id: TaskId,
    pub title: String,
    pub state: TaskState,
}

#[derive(Clone, Default)]
pub struct CancellationToken {
    flag: Arc<AtomicBool>,
}

impl CancellationToken {
    pub fn cancel(&self) {
        self.flag.store(true, Ordering::SeqCst);
    }

    pub fn is_cancelled(&self) -> bool {
        self.flag.load(Ordering::SeqCst)
    }
}

pub type TaskWork = Box<dyn FnOnce(&CancellationToken, &mut dyn FnMut(f32)) + Send + 'static>;

struct Job {
    id: TaskId,
    work: TaskWork,
}

struct TaskEntry {
    title: String,
    state: TaskState,
    token: CancellationToken,
}

struct Shared {
    tasks: Mutex<Vec<(TaskId, TaskEntry)>>,
    events: Sender<TaskSnapshot>,
}

/// Queue and worker pool for background tasks. Work runs on blocking worker
/// threads because a GPUI app has no async runtime; the UI polls
/// [`TaskManager::drain_events`] from a timer to pick up state changes.
pub struct TaskManager {
    shared: Arc<Shared>,
    queue: Mutex<SyncSender<Job>>,
    inbox: Mutex<mpsc::Receiver<TaskSnapshot>>,
    next_id: Mutex<TaskId>,
}

impl TaskManager {
    /// Create a bounded worker pool. `concurrency` is the maximum number of
    /// tasks that may run at the same time; `MAX_PENDING_JOBS` bounds the queue.
    pub fn new(concurrency: usize) -> Arc<Self> {
        let concurrency = concurrency.max(1);
        let (event_tx, event_rx) = mpsc::channel();
        let (job_tx, job_rx) = mpsc::sync_channel::<Job>(MAX_PENDING_JOBS);
        let job_rx = Arc::new(Mutex::new(job_rx));
        let shared = Arc::new(Shared {
            tasks: Mutex::new(Vec::new()),
            events: event_tx,
        });

        for worker_index in 0..concurrency {
            let job_rx = Arc::clone(&job_rx);
            let shared = Arc::clone(&shared);
            let _ = std::thread::Builder::new()
                .name(format!("task-worker-{worker_index}"))
                .spawn(move || loop {
                    let job = {
                        let guard = job_rx.lock().unwrap_or_else(|error| error.into_inner());
                        guard.recv()
                    };
                    let Ok(job) = job else {
                        break;
                    };
                    run_job(&shared, job);
                });
        }

        Arc::new(Self {
            shared,
            queue: Mutex::new(job_tx),
            inbox: Mutex::new(event_rx),
            next_id: Mutex::new(1),
        })
    }

    /// Collect every state change published since the last drain. The GPUI UI
    /// calls this from a 500 ms timer instead of subscribing to a stream.
    pub fn drain_events(&self) -> Vec<TaskSnapshot> {
        let rx = self.inbox.lock().unwrap_or_else(|error| error.into_inner());
        let mut out = Vec::new();
        while let Ok(event) = rx.try_recv() {
            out.push(event);
        }
        out
    }

    pub fn enqueue<W>(&self, title: impl Into<String>, work: W) -> Result<TaskId, &'static str>
    where
        W: FnOnce(&CancellationToken, &mut dyn FnMut(f32)) + Send + 'static,
    {
        let work: TaskWork = Box::new(work);
        let id = {
            let mut next = self
                .next_id
                .lock()
                .unwrap_or_else(|error| error.into_inner());
            let id = *next;
            *next += 1;
            id
        };
        let entry = TaskEntry {
            title: title.into(),
            state: TaskState::Queued,
            token: CancellationToken::default(),
        };
        {
            let mut tasks = self
                .shared
                .tasks
                .lock()
                .unwrap_or_else(|error| error.into_inner());
            tasks.push((id, entry));
        }
        let sender = self.queue.lock().unwrap_or_else(|error| error.into_inner());
        match sender.try_send(Job { id, work }) {
            Ok(()) => {
                drop(sender);
                self.emit_snapshot(id);
                Ok(id)
            }
            Err(TrySendError::Full(_)) => {
                drop(sender);
                self.set_state(id, TaskState::Failed("Task queue is full".into()));
                Err("Task queue is full")
            }
            Err(TrySendError::Disconnected(_)) => {
                drop(sender);
                self.set_state(id, TaskState::Failed("Worker pool is closed".into()));
                Err("Worker pool is closed")
            }
        }
    }

    pub fn cancel(&self, id: TaskId) {
        let token = {
            let tasks = self
                .shared
                .tasks
                .lock()
                .unwrap_or_else(|error| error.into_inner());
            tasks
                .iter()
                .find(|(task_id, _)| *task_id == id)
                .map(|(_, entry)| entry.token.clone())
        };
        let Some(token) = token else {
            return;
        };
        token.cancel();
        let should_mark_now = {
            let mut tasks = self
                .shared
                .tasks
                .lock()
                .unwrap_or_else(|error| error.into_inner());
            match tasks.iter_mut().find(|(task_id, _)| *task_id == id) {
                Some((_, entry))
                    if matches!(entry.state, TaskState::Queued | TaskState::Running { .. }) =>
                {
                    entry.state = TaskState::Cancelled;
                    true
                }
                _ => false,
            }
        };
        if should_mark_now {
            self.emit_snapshot(id);
        }
    }

    pub fn snapshot(&self) -> Vec<TaskSnapshot> {
        let tasks = self
            .shared
            .tasks
            .lock()
            .unwrap_or_else(|error| error.into_inner());
        tasks
            .iter()
            .map(|(id, entry)| TaskSnapshot {
                id: *id,
                title: entry.title.clone(),
                state: entry.state.clone(),
            })
            .collect()
    }

    pub fn clear_finished(&self) -> usize {
        let mut tasks = self
            .shared
            .tasks
            .lock()
            .unwrap_or_else(|error| error.into_inner());
        let before = tasks.len();
        tasks.retain(|(_, entry)| {
            !matches!(
                entry.state,
                TaskState::Completed | TaskState::Cancelled | TaskState::Failed(_)
            )
        });
        before - tasks.len()
    }

    fn set_state(&self, id: TaskId, state: TaskState) {
        let changed = {
            let mut tasks = self
                .shared
                .tasks
                .lock()
                .unwrap_or_else(|error| error.into_inner());
            match tasks.iter_mut().find(|(task_id, _)| *task_id == id) {
                Some((_, entry)) => {
                    // A cooperative cancel wins over a late worker result.
                    if entry.state == TaskState::Cancelled {
                        false
                    } else {
                        entry.state = state;
                        true
                    }
                }
                None => false,
            }
        };
        if changed {
            self.emit_snapshot(id);
        }
    }

    fn emit_snapshot(&self, id: TaskId) {
        let snapshot = {
            let tasks = self
                .shared
                .tasks
                .lock()
                .unwrap_or_else(|error| error.into_inner());
            tasks
                .iter()
                .find(|(task_id, _)| *task_id == id)
                .map(|(_, entry)| TaskSnapshot {
                    id,
                    title: entry.title.clone(),
                    state: entry.state.clone(),
                })
        };
        if let Some(snapshot) = snapshot {
            let _ = self.shared.events.send(snapshot);
        }
    }

    #[cfg(test)]
    fn status_of(&self, id: TaskId) -> Option<TaskState> {
        let tasks = self
            .shared
            .tasks
            .lock()
            .unwrap_or_else(|error| error.into_inner());
        tasks
            .iter()
            .find(|(task_id, _)| *task_id == id)
            .map(|(_, entry)| entry.state.clone())
    }
}

fn run_job(shared: &Shared, job: Job) {
    let token = {
        let tasks = shared
            .tasks
            .lock()
            .unwrap_or_else(|error| error.into_inner());
        match tasks.iter().find(|(task_id, _)| *task_id == job.id) {
            Some((_, entry)) => entry.token.clone(),
            None => return,
        }
    };
    if token.is_cancelled() {
        return;
    }

    set_running(shared, job.id, 0.0);
    let mut progress_cb = |progress: f32| {
        let progress = progress.clamp(0.0, 1.0);
        set_running(shared, job.id, progress);
    };

    (job.work)(&token, &mut progress_cb);

    let result = if token.is_cancelled() {
        TaskState::Cancelled
    } else {
        TaskState::Completed
    };
    let mut tasks = shared
        .tasks
        .lock()
        .unwrap_or_else(|error| error.into_inner());
    if let Some((_, entry)) = tasks.iter_mut().find(|(task_id, _)| *task_id == job.id) {
        if entry.state == TaskState::Cancelled {
            return;
        }
        entry.state = result.clone();
        let _ = shared.events.send(TaskSnapshot {
            id: job.id,
            title: entry.title.clone(),
            state: result,
        });
    }
}

fn set_running(shared: &Shared, id: TaskId, progress: f32) {
    let mut tasks = shared
        .tasks
        .lock()
        .unwrap_or_else(|error| error.into_inner());
    if let Some((_, entry)) = tasks.iter_mut().find(|(task_id, _)| *task_id == id) {
        if entry.state == TaskState::Cancelled {
            return;
        }
        entry.state = TaskState::Running { progress };
        let _ = shared.events.send(TaskSnapshot {
            id,
            title: entry.title.clone(),
            state: entry.state.clone(),
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        sync::atomic::AtomicU32,
        thread,
        time::{Duration, Instant},
    };

    fn wait_for<F: Fn(&TaskManager) -> bool>(manager: &TaskManager, predicate: F) -> bool {
        let deadline = Instant::now() + Duration::from_secs(5);
        while Instant::now() < deadline {
            if predicate(manager) {
                return true;
            }
            thread::sleep(Duration::from_millis(10));
        }
        false
    }

    #[test]
    fn runs_jobs_and_reports_completion() {
        let manager = TaskManager::new(2);
        let id = manager
            .enqueue("demo", |_token, progress| {
                progress(0.5);
                progress(1.0);
            })
            .unwrap();
        assert!(wait_for(&manager, |m| matches!(
            m.status_of(id),
            Some(TaskState::Completed)
        )));
    }

    #[test]
    fn limits_concurrency() {
        let active = Arc::new(AtomicU32::new(0));
        let peak = Arc::new(AtomicU32::new(0));
        let manager = TaskManager::new(2);
        let mut ids = Vec::new();
        for _ in 0..5 {
            let active = Arc::clone(&active);
            let peak = Arc::clone(&peak);
            ids.push(
                manager
                    .enqueue("job", move |_token, _progress| {
                        let now = active.fetch_add(1, Ordering::SeqCst) + 1;
                        peak.fetch_max(now, Ordering::SeqCst);
                        thread::sleep(Duration::from_millis(60));
                        active.fetch_sub(1, Ordering::SeqCst);
                    })
                    .unwrap(),
            );
        }
        assert!(wait_for(&manager, |m| {
            ids.iter()
                .all(|id| matches!(m.status_of(*id), Some(TaskState::Completed)))
        }));
        assert!(peak.load(Ordering::SeqCst) <= 2);
    }

    #[test]
    fn cancellation_is_cooperative() {
        let manager = TaskManager::new(1);
        let started = Arc::new(AtomicBool::new(false));
        let started_clone = Arc::clone(&started);
        let id = manager
            .enqueue("long", move |token, _progress| {
                started_clone.store(true, Ordering::SeqCst);
                while !token.is_cancelled() {
                    thread::sleep(Duration::from_millis(10));
                }
            })
            .unwrap();
        assert!(wait_for(&manager, |_| started.load(Ordering::SeqCst)));
        manager.cancel(id);
        assert!(wait_for(&manager, |m| matches!(
            m.status_of(id),
            Some(TaskState::Cancelled)
        )));
    }

    #[test]
    fn drain_events_yields_each_snapshot_once() {
        let manager = TaskManager::new(1);
        let id = manager
            .enqueue("drain", |_token, progress| {
                progress(0.5);
            })
            .unwrap();
        let deadline = Instant::now() + Duration::from_secs(5);
        let mut drained = Vec::new();
        while Instant::now() < deadline {
            drained.extend(manager.drain_events());
            if drained
                .iter()
                .any(|event| event.id == id && matches!(event.state, TaskState::Completed))
            {
                break;
            }
            thread::sleep(Duration::from_millis(10));
        }
        assert!(drained
            .iter()
            .any(|event| { event.id == id && matches!(event.state, TaskState::Completed) }));
        assert!(manager.drain_events().is_empty());
    }
}
