

use crate::config::{Account, Secret};
use crate::providers::{self, Job, SyncOutput};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender};
use std::time::{Duration, Instant};

pub enum Cmd {
    Configure { jobs: Vec<Job>, interval: Duration },
    SyncNow,
}

pub enum Msg {
    SyncStarted,
    AccountSynced { account_id: String, result: Result<SyncOutput, String>, secret: Secret },
    SyncFinished,
    Connected { account: Account, secret: Secret, output: SyncOutput },
    ConnectFailed(String),
    EventCreated { account_id: String, event: crate::model::NewEvent, result: Result<(), String> },
    EventChanged {
        account_id: String,
        original: crate::model::Event,
        scope: crate::model::Scope,
        event: Option<crate::model::NewEvent>,
        result: Result<(), String>,
    },
    UpdateChecked { manual: bool, result: Result<Option<crate::update::Release>, String> },
    SettingsFile { export: bool, path: std::path::PathBuf },
}

pub fn create_event(mut job: Job, event: crate::model::NewEvent, tx: Sender<Msg>, notify: impl Fn() + Send + 'static) {
    std::thread::spawn(move || {
        let result = providers::create_event(&mut job, &event).map_err(|e| format!("{e:#}"));
        let account_id = job.account.id.clone();
        let _ = tx.send(Msg::EventCreated { account_id, event, result });
        notify();
    });
}

pub fn change_event(
    mut job: Job,
    original: crate::model::Event,
    event: Option<crate::model::NewEvent>,
    scope: crate::model::Scope,
    tx: Sender<Msg>,
    notify: impl Fn() + Send + 'static,
) {
    std::thread::spawn(move || {
        let result = match &event {
            Some(ev) => providers::update_event(&mut job, &original, ev, scope),
            None => providers::delete_event(&mut job, &original, scope),
        }
        .map_err(|e| format!("{e:#}"));
        let account_id = job.account.id.clone();
        let _ = tx.send(Msg::EventChanged { account_id, original, scope, event, result });
        notify();
    });
}

pub fn spawn(tx: Sender<Msg>, notify: impl Fn() + Send + Sync + 'static) -> Sender<Cmd> {
    let (cmd_tx, cmd_rx) = std::sync::mpsc::channel();
    std::thread::Builder::new()
        .name("sync".into())
        .spawn(move || worker(cmd_rx, tx, notify))
        .expect("failed to start sync thread");
    cmd_tx
}

fn worker(rx: Receiver<Cmd>, tx: Sender<Msg>, notify: impl Fn() + Sync) {
    let mut jobs: Vec<Job> = Vec::new();
    let mut interval = Duration::from_secs(600);
    let mut next_sync = Instant::now() + interval;

    loop {
        let wait = next_sync.saturating_duration_since(Instant::now());
        let run = match rx.recv_timeout(wait) {
            Ok(Cmd::Configure { jobs: j, interval: i }) => {
                jobs = j;
                interval = i.max(Duration::from_secs(60));
                next_sync = next_sync.min(Instant::now() + interval);
                false
            }
            Ok(Cmd::SyncNow) => true,
            Err(RecvTimeoutError::Timeout) => true,
            Err(RecvTimeoutError::Disconnected) => return,
        };
        if !run {
            continue;
        }
        while let Ok(cmd) = rx.try_recv() {
            if let Cmd::Configure { jobs: j, interval: i } = cmd {
                jobs = j;
                interval = i.max(Duration::from_secs(60));
            }
        }

        let _ = tx.send(Msg::SyncStarted);
        notify();
        let network_failed = std::sync::atomic::AtomicBool::new(false);
        std::thread::scope(|s| {
            for job in jobs.iter_mut() {
                let tx = &tx;
                let notify = &notify;
                let network_failed = &network_failed;
                s.spawn(move || {
                    let result = providers::sync(job).map_err(|e| format!("{e:#}"));
                    if result.as_ref().is_err_and(|e| is_network_error(e)) {
                        network_failed.store(true, std::sync::atomic::Ordering::Relaxed);
                    }
                    let _ = tx.send(Msg::AccountSynced {
                        account_id: job.account.id.clone(),
                        result,
                        secret: job.secret.clone(),
                    });
                    notify();
                });
            }
        });
        let _ = tx.send(Msg::SyncFinished);
        notify();
        let offline = network_failed.load(std::sync::atomic::Ordering::Relaxed);
        next_sync = Instant::now() + if offline { interval.min(Duration::from_secs(60)) } else { interval };
    }
}

pub fn is_network_error(e: &str) -> bool {
    e.contains("Network error")
}

pub fn connect(mut job: Job, tx: Sender<Msg>, notify: impl Fn() + Send + 'static, sign_in: impl FnOnce(&mut Job) -> anyhow::Result<()> + Send + 'static) {
    std::thread::spawn(move || {
        let result = sign_in(&mut job).and_then(|_| providers::sync(&mut job));
        let msg = match result {
            Ok(output) => Msg::Connected { account: job.account, secret: job.secret, output },
            Err(e) => Msg::ConnectFailed(format!("{e:#}")),
        };
        let _ = tx.send(msg);
        notify();
    });
}
