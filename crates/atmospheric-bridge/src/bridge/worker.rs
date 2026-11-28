//! Spawn the unchanged `atmospheric::worker` and connect it to a journal.
//!
//! This is the HTTP counterpart of the stdio binary's main loop: commands go
//! into the worker's std channel, and a dedicated pump thread moves every
//! emitted event into the [`Journal`]. When the worker thread ends (after
//! `Shutdown`, or on a startup failure) its event sender drops, the pump
//! marks the journal stopped, and the HTTP server shuts down.

use std::sync::mpsc::{Sender, channel};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{SystemTime, UNIX_EPOCH};

use atmospheric::worker::{WorkerOptions, spawn};
use atmospheric::{Command, Event};

use crate::journal::buffer::Journal;

/// Why a command could not be queued.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SendError {
    /// The worker has shut down; no further commands are accepted.
    Stopped,
}

/// A running worker plus its event journal.
#[derive(Debug)]
pub struct Bridge {
    /// `None` once `Shutdown` has been queued: dropping the sender also ends
    /// the worker's internal command thread.
    commands: Mutex<Option<Sender<Command>>>,
    journal: Arc<Journal>,
    worker: Mutex<Option<JoinHandle<()>>>,
    instance: String,
}

impl Bridge {
    /// Spawn the worker with `options` and a journal of `capacity` events.
    pub fn start(options: WorkerOptions, capacity: usize) -> std::io::Result<Arc<Self>> {
        let (command_tx, command_rx) = channel::<Command>();
        let (event_tx, event_rx) = channel::<Event>();
        let journal = Arc::new(Journal::new(capacity));

        let pump_journal = Arc::clone(&journal);
        std::thread::Builder::new()
            .name("atmospheric-bridge-events".into())
            .spawn(move || {
                for event in event_rx {
                    pump_journal.push(&event);
                }
                pump_journal.stop();
            })?;
        let worker = spawn(command_rx, event_tx, options);

        Ok(Arc::new(Self {
            commands: Mutex::new(Some(command_tx)),
            journal,
            worker: Mutex::new(Some(worker)),
            instance: instance_id(),
        }))
    }

    /// The journal the HTTP handlers read.
    pub fn journal(&self) -> &Journal {
        &self.journal
    }

    /// An identifier unique to this bridge process. Sequence numbers restart
    /// at 1 in every process, so a client that sees a different instance
    /// must reset its cursor to 0.
    pub fn instance(&self) -> &str {
        &self.instance
    }

    /// Whether the worker is still accepting commands.
    pub fn is_running(&self) -> bool {
        !self.journal.is_stopped() && self.lock_commands().is_some()
    }

    /// Queue one command. Returns the journal cursor taken just before it was
    /// queued: every event the command causes has a larger sequence number.
    pub fn send(&self, command: Command) -> Result<u64, SendError> {
        if self.journal.is_stopped() {
            return Err(SendError::Stopped);
        }
        let mut commands = self.lock_commands();
        let sender = commands.as_ref().ok_or(SendError::Stopped)?;
        let cursor = self.journal.latest();
        let shutdown = matches!(command, Command::Shutdown);
        sender.send(command).map_err(|_| SendError::Stopped)?;
        if shutdown {
            *commands = None;
        }
        Ok(cursor)
    }

    /// Ask the worker to shut down (a no-op once it has).
    pub fn shutdown(&self) {
        let _ = self.send(Command::Shutdown);
    }

    /// Wait for the worker thread to finish. Call after [`Bridge::shutdown`]
    /// or once the journal is stopped.
    pub fn join(&self) {
        let handle = self
            .worker
            .lock()
            .unwrap_or_else(|poison| poison.into_inner())
            .take();
        if let Some(handle) = handle {
            let _ = handle.join();
        }
    }

    fn lock_commands(&self) -> std::sync::MutexGuard<'_, Option<Sender<Command>>> {
        self.commands
            .lock()
            .unwrap_or_else(|poison| poison.into_inner())
    }
}

/// Process id plus start time: unique enough to tell bridge restarts apart,
/// and carries no secret.
fn instance_id() -> String {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_nanos());
    format!("{:x}-{:x}", std::process::id(), nanos)
}
