use super::*;

/// Warns in Logs before Play / Prepare Shaders when foreign
/// files (such as Victory/ReVictory or LarpCity shader packs) are mixed into
/// VODKA's `shader-replace/` folder.
pub(super) fn warn_foreign_shaders(config: &Config, root: &Path, output: &mut Output) {
    let Some(dir) = crate::pcsetup::resolve_shader_replace_dir(config, root) else {
        return;
    };
    let audit = crate::pcsetup::audit_shader_replace(&dir);
    if audit.foreign_files.is_empty() {
        return;
    }
    let marker = if audit.has_victory_marker {
        " (Victory / ReVictory shader pack detected)"
    } else {
        ""
    };
    output.note(format!(
        "Warning: found {} foreign file(s) in shader-replace{marker} — foreign shader packs can cause missing pipelines or a black 3D world. Open System → Remove foreign shaders to clean it.",
        audit.foreign_files.len(),
    ));
}

pub(super) struct RunReport {
    pub(super) exit: ExitStatus,
    pub(super) pid: u32,
    pub(super) started: u64,
    pub(super) unknown_prepare: bool,
    pub(super) compatibility_mode: bool,
    pub(super) diagnostics: Diagnostics,
}

// Reserve the operation without holding the state mutex across setup, I/O
// or process waits. Early errors and worker completion both release it.
struct Operation(Runner);

impl Status {
    fn starting(kind: Kind) -> Self {
        Self {
            kind,
            active: true,
            message: String::new(),
            done: None,
            total: None,
            failed: false,
            cancelled: false,
            startup_error: None,
            crash: None,
        }
    }
}

impl Operation {
    // Consuming both the guard and status limits the worker to one final event.
    // Keep the slot reserved until that event has been published.
    fn finish(self, mut status: Status, message: String, emit: impl FnOnce(&Status)) {
        status.active = false;
        status.message = message;
        emit(&status);
    }
}

impl Drop for Operation {
    fn drop(&mut self) {
        *self.0.active.lock().unwrap() = Active::default();
    }
}

#[derive(Debug)]
struct Cancelled;
impl std::fmt::Display for Cancelled {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Operation canceled")
    }
}
impl std::error::Error for Cancelled {}

impl Runner {
    fn reserve(&self, kind: Kind) -> Result<Operation> {
        let mut active = self.active.lock().unwrap();
        ensure!(active.kind.is_none(), "An operation is already running");
        *active = Active {
            kind: Some(kind),
            cancelled: false,
        };
        Ok(Operation(self.clone()))
    }

    fn check_cancelled(&self) -> Result<()> {
        ensure!(!self.active.lock().unwrap().cancelled, Cancelled);
        Ok(())
    }

    pub fn busy(&self) -> bool {
        self.active.lock().unwrap().kind.is_some()
    }

    pub fn stop(&self) -> Result<()> {
        let mut active = self.active.lock().unwrap();
        if active.kind.is_some() {
            active.cancelled = true;
        }
        Ok(())
    }

    pub fn start(
        &self,
        app: AppHandle,
        base: &Path,
        config: Config,
        kind: Kind,
        changes: Values,
    ) -> Result<()> {
        let operation = self.reserve(kind)?;
        config.validate()?;
        crate::platform::ready(base)?;
        let mut config = config;
        let ctx = LaunchContext::new(&mut config, kind)?;
        let root = runtime_dir(&config.paths.larp_exe)?;
        let launcher = crate::shortcut::launcher_path(&app)?;
        let installation = crate::instance::lock_runner(&app, &root, &launcher)?;
        let hardware = crate::hardware::detect();
        let vendor = hardware.vendor_id;
        wine_plan(&mut config, &hardware, base, &root, kind, &changes)?;
        let nvidia = configure_for_vendor(&mut config, kind, vendor)?;
        self.check_cancelled()?;
        let first = planned(&ctx, &config, &root, kind, false)?;
        self.check_cancelled()?;
        if kind == Kind::Play {
            let changes = ctx.settings_changes(&config, changes);
            settings::save(&config.paths.data_dir, &changes)?;
        }
        let logs = base.join("logs");
        fs::create_dir_all(&logs)?;
        let log = OpenOptions::new()
            .create(true)
            .append(true)
            .open(logs.join("launcher.log"))?;
        let mut output = Output {
            installation,
            app,
            log,
            history: self.history.clone(),
            status: Status::starting(kind),
        };
        let runner = self.clone();
        let learning_base = base.to_path_buf();
        output.message(format!("Starting {}", kind.label()));
        thread::spawn(move || {
            output.note(format!(
                "{} • {}",
                kind.label(),
                config.paths.larp_exe.display()
            ));
            if let Some(plan) = &config.launch.auto_plan {
                if std::env::var("VODKA_DEV18_GRAPHICS_TRIAL").as_deref() == Ok("auto") && plan.trial.is_none() {
                    output.note("Wine calibration: automatic graphics profile reuse is disabled in this checkpoint; using ordinary Automatic.");
                }
                if let Some(trial) = plan.trial {
                    output.note(format!("Wine Dev18 trial: {} / {} / {} seed; fixed upscaler scale, 60 cap, runtime support checks apply; no live quality learning. Confirm actual applied state in runtime log.", trial.name(), plan.console, plan.quality));
                    if let Some(context) = &plan.trial_context {
                        // Unique across launches, independent of filenames or copied logs.
                        let time = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_nanos();
                        static SESSION: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
                        let seq = SESSION.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                        output.note(format!("Wine Dev19 session: id={time:032x}{:08x}{seq:016x}", std::process::id()));
                        output.note(format!("Wine Dev18 calibration: context={} adapter={} candidate={} target={}", context.key,context.adapter,trial.name(),plan.target));
                        output.note(format!("Wine calibration profile directory: {}",learning_base.display()));
                    }
                } else {
                    output.note(format!("Martini Intelligence: {} native FPS diagnostic target; quality lock preserves selected console, scale, cap, textures and graphics features. Automatic resolution changes and learned policy reuse are suspended for validation.", plan.target));
                }
            }
            if config.launch.auto_plan.as_ref().and_then(|p| p.learning.as_ref()).is_some_and(|l| l.veto) {
                output.note("Wine Auto: prior failed calibration may be suppressed for the matching context (seven-day expiry).");
            }
            let result = runner.run(&ctx, first, &config, &root, nvidia, hardware.gpu.as_deref(), &mut output);
            if kind == Kind::Play
                && config.launch.auto_minimize
                && let Some(window) = output.app.get_webview_window("main")
            {
                let _ = window.unminimize();
                let _ = window.set_focus();
            }
            let cancelled = runner.active.lock().unwrap().cancelled;
            // A signal delivery or wait error is a failure even after Stop.
            output.status.cancelled =
                cancelled && result.as_ref().err().is_none_or(|e| e.is::<Cancelled>());
            if !cancelled && let (Ok(report), Some(learning)) = (&result, config.launch.auto_plan.as_ref().and_then(|p| p.learning.as_ref()))
                && report.diagnostics.auto_adapter.as_deref() == Some(learning.adapter.as_str()) {
                let recorded = if learning.worker_mode {
                    if !report.exit.success() && report.diagnostics.worker_started {
                        Some(crate::auto_profile::record_interrupted(&learning_base, learning).map(|_| "Wine Auto: quarantined worker experiment after an abnormal exit; cause unknown."))
                    } else if report.exit.success() && !report.diagnostics.worker_conflict
                        && crate::auto_profile::worker_title_matches(learning, &config.paths.data_dir) {
                        report.diagnostics.worker_result.map(|(full,selected)| crate::auto_profile::record_worker(&learning_base, learning, full, selected)
                            .map(|_| "Wine Auto: recorded one conclusive worker calibration session."))
                    } else { None }
                } else if !report.exit.success() && report.diagnostics.auto_trial_pending {
                    // Conservative quarantine, not a claim that the optimization caused the crash.
                    Some(crate::auto_profile::record_interrupted(&learning_base, learning).map(|_| "Wine Auto: quarantined learned settings after an abnormal exit during a trial; cause unknown."))
                } else if report.exit.success() && report.diagnostics.auto_trial_rejected {
                    Some(crate::auto_profile::record_rejection(&learning_base, learning).map(|_| "Wine Auto: recorded a failed trial for this hardware and configuration."))
                } else if report.exit.success() {
                    let stable = report.diagnostics.auto_stable.filter(|(_,fps)| config.launch.auto_plan.as_ref().is_some_and(|p| *fps>=f64::from(p.target)));
                    let edges = report.diagnostics.auto_edges;
                    (stable.is_some() || edges!=0).then(|| crate::auto_profile::record_outcome(&learning_base, learning, stable, edges)
                        .map(|_| "Wine Auto: recorded stable windows and rejected transitions for the next calibration."))
                } else { None };
                match recorded {
                    Some(Ok(message)) => output.note(message),
                    Some(Err(error)) => output.note(format!("Wine Auto: learning not saved: {error}")),
                    None => {},
                }
            }
            if let Some(plan) = &config.launch.auto_plan
                && let (Some(trial),Some(context)) = (plan.trial,plan.trial_context.as_ref()) {
                let clean = !cancelled && result.as_ref().is_ok_and(|report|
                    report.exit.success() && report.diagnostics.auto_adapter.as_deref() == Some(context.adapter.as_str()))
                    && context.unchanged(&config.paths.data_dir);
                output.note(format!("Wine Dev18 calibration end: context={} candidate={} clean={}",context.key,trial.name(),u8::from(clean)));
                if !cancelled && !matches!(trial,crate::auto_profile::GraphicsTrial::Baseline)
                    && !result.as_ref().is_ok_and(|r| r.exit.success()) {
                    match crate::auto_profile::quarantine_graphics(&learning_base,context,plan.target,trial) {
                        Ok(()) => output.note("Wine calibration: candidate quarantined for seven days after abnormal exit; cause unknown. Use auto or remove trial override for ordinary settings."),
                        Err(e) => output.note(format!("Wine calibration: could not save quarantine: {e}")),
                    }
                }
            }
            let message = if output.status.cancelled {
                if kind == Kind::Play {
                    "Game stopped".into()
                } else {
                    "Operation canceled".into()
                }
            } else {
                match result {
                    Ok(report)
                        if crate::platform::WRAPPED
                            && kind == Kind::Shaders
                            && report.diagnostics.preparation.cache_error =>
                    {
                        output.status.failed = true;
                        report
                            .diagnostics
                            .preparation
                            .outcome(&config.launch.prepare_mode)
                            .1
                    }
                    Ok(report) if report.exit.success() && report.compatibility_mode => {
                        "Shader translation finished in compatibility mode".into()
                    }
                    Ok(report)
                        if kind == Kind::Shaders
                            && report.exit.success()
                            && crate::platform::WRAPPED =>
                    {
                        let (failed, message) = report
                            .diagnostics
                            .preparation
                            .outcome(&config.launch.prepare_mode);
                        output.status.failed = failed;
                        message
                    }
                    Ok(report)
                        if (report.exit.success()
                            && report.diagnostics.preparation.incomplete())
                            || (report.exit.code() == Some(1)
                                && report.diagnostics.preparation.cache_error) =>
                    {
                        output.status.failed = true;
                        if let Some(total) = report.diagnostics.preparation.no_shaders {
                            output.status.done = Some(total);
                            output.status.total = Some(total);
                        }
                        "Shader preparation incomplete".into()
                    }
                    Ok(report) if report.exit.success() => format!("{} finished", kind.label()),
                    Ok(report) if kind == Kind::Profile && report.exit.code() == Some(3) => {
                        "NVIDIA shader profile needs no changes".into()
                    }
                    Ok(report) => {
                        output.status.failed = true;
                        if kind == Kind::Profile && report.exit.code() == Some(2) {
                            "NVIDIA shader profile requires administrator rights".into()
                        } else {
                            let (message, startup_error, crash) =
                                diagnose_exit(kind, &report, &root, &config.paths.data_dir, vendor);
                            output.status.startup_error = startup_error;
                            output.status.crash = crash;
                            if let Some(hint) =
                                report.diagnostics.archive_hint(kind, report.exit.code())
                            {
                                output.note(message);
                                hint.to_owned()
                            } else {
                                message
                            }
                        }
                    }
                    Err(error) => {
                        output.status.failed = true;
                        format!("{error:#}")
                    }
                }
            };
            output.note(&message);
            operation.finish(output.status, message, |status| {
                let _ = output.app.emit("process-status", status);
            });
        });
        Ok(())
    }

    fn run(
        &self,
        ctx: &LaunchContext,
        mut first: Command,
        config: &Config,
        root: &Path,
        nvidia: bool,
        gpu: Option<&str>,
        output: &mut Output,
    ) -> Result<RunReport> {
        let kind = output.status.kind;
        if apply_truekeys_compat(
            &mut first,
            kind,
            &config.paths.game_dir,
            ctx.mouse_override().as_deref(),
        ) {
            output.note(
                "TrueKeys files detected. Selected game-window mouse input for this launch (LARP_MOUSE_RAW_THREAD=0).",
            );
        }
        match kind {
            Kind::Play => {
                let bindings = &config.paths.bindings;
                if !bindings.as_os_str().is_empty() && !bindings.exists() {
                    output.note(format!(
                        "Saved key bindings file {} is missing. Using default bindings location.",
                        bindings.display()
                    ));
                }
                crate::pcsetup::repair_bundled_promoted_sidecars(config, root);
                warn_foreign_shaders(config, root, output);
                if nvidia {
                    ensure_nvprofile(gpu, &config.paths.larp_exe, root, output);
                }
            }
            Kind::Shaders => {
                crate::pcsetup::repair_bundled_promoted_sidecars(config, root);
                warn_foreign_shaders(config, root, output);
            }
            Kind::Profile => {}
        };
        let report = self.execute(
            first,
            output,
            kind == Kind::Play && config.launch.auto_minimize,
        )?;
        if kind == Kind::Profile
            && report.exit.code() == Some(2)
            && !self.active.lock().unwrap().cancelled
        {
            output.message("Applying NVIDIA shader profile (UAC prompt)…");
            if run_nvprofile_elevated(&config.paths.larp_exe, root) {
                let recheck = planned(ctx, config, root, kind, false)?;
                return self.execute(recheck, output, false);
            }
        }
        if self.should_translate(kind, &report, &config.launch.prepare_mode)? {
            output.status.done = None;
            output.status.total = None;
            output.message("Translating shaders in compatibility mode");
            output.note("This runtime uses translate. Compatibility mode may leave the gameplay cache unchanged.");
            self.check_cancelled()?;
            let fallback = planned(ctx, config, root, kind, true)?;
            let mut report = self.execute(fallback, output, false)?;
            report.compatibility_mode = true;
            return Ok(report);
        }
        Ok(report)
    }

    pub(super) fn should_translate(
        &self,
        kind: Kind,
        report: &RunReport,
        mode: &str,
    ) -> Result<bool> {
        let fallback = kind == Kind::Shaders
            && !report.exit.success()
            && report.unknown_prepare
            && !self.active.lock().unwrap().cancelled;
        if fallback {
            ensure!(
                mode != "balanced",
                "Balanced requires a newer VODKA core. Update or choose Fast or Full."
            );
        }
        Ok(fallback)
    }

    fn execute(
        &self,
        command: Command,
        output: &mut Output,
        minimize_window: bool,
    ) -> Result<RunReport> {
        self.check_cancelled()?;
        let started = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs();
        let mut running = crate::platform::RunningChild::spawn(command, &mut output.installation)?;
        // The Unix wrapper's PID cannot identify a guest crash record.
        let pid = if !crate::platform::WRAPPED {
            running.child.id()
        } else {
            0
        };
        let stdout = running.child.stdout.take().unwrap();
        let stderr = running.child.stderr.take().unwrap();

        if output.status.kind == Kind::Play {
            output.message(if !crate::platform::WRAPPED {
                "Game running"
            } else {
                "Starting the Linux runner"
            });
            if !crate::platform::WRAPPED
                && minimize_window
                && let Some(window) = output.app.get_webview_window("main")
            {
                let _ = window.minimize();
            }
        } else if output.status.kind == Kind::Profile {
            output.message("Applying NVIDIA shader profile");
        } else if !output.status.message.starts_with("Translating") {
            output.message("Preparing shaders");
        }
        let (send, receive) = mpsc::sync_channel(256);
        let error_send = send.clone();
        thread::spawn(move || read_lines(stdout, "stdout", send));
        thread::spawn(move || read_lines(stderr, "stderr", error_send));
        let mut unknown_prepare = false;
        let mut diagnostics = Diagnostics::default();
        let mut guest_started = false;
        let mut exit = None;
        let mut disconnected = false;
        let mut exited_at = None;
        while exit.is_none() || !disconnected {
            let mut lines = Vec::new();
            match receive.recv_timeout(Duration::from_millis(60)) {
                Ok(line) => lines.push(line),
                Err(mpsc::RecvTimeoutError::Disconnected) => disconnected = true,
                Err(mpsc::RecvTimeoutError::Timeout) => {}
            }
            for _ in 0..255 {
                match receive.try_recv() {
                    Ok(line) => lines.push(line),
                    Err(mpsc::TryRecvError::Disconnected) => {
                        disconnected = true;
                        break;
                    }
                    Err(mpsc::TryRecvError::Empty) => break,
                }
            }
            let mut update = None;
            for line in &lines {
                let lower = line.text.to_ascii_lowercase();
                if crate::platform::WRAPPED
                    && !guest_started
                    && output.status.kind == Kind::Play
                    && (lower.contains("larp_gpu::") || lower.contains("larp_loader::"))
                {
                    guest_started = true;
                    output.message("Game running");
                    if minimize_window && let Some(window) = output.app.get_webview_window("main") {
                        let _ = window.minimize();
                    }
                }
                diagnostics.observe(output.status.kind, line, &lower);
                if crate::platform::WRAPPED && output.status.kind == Kind::Shaders {
                    diagnostics.preparation.combined(line);
                }
                unknown_prepare |= unsupported_preparation(&lower);
                if output.status.kind == Kind::Shaders {
                    if let Some((done, total)) = progress(&line.text) {
                        output.status.done = Some(done);
                        output.status.total = Some(total);
                        update = Some(line.text.clone());
                    } else if lower.starts_with("containers ") || lower.starts_with("programs ") {
                        update = Some(line.text.clone());
                    }
                }
            }
            if !lines.is_empty() {
                output.lines(&lines);
            }
            if let Some(message) = update {
                output.message(message);
            }
            if exit.is_none() {
                let cancelled = self.active.lock().unwrap().cancelled;
                exit = match running.poll(cancelled) {
                    Ok(status) => status,
                    Err(error) => {
                        // A failed signal must surface promptly. Keep a reaper
                        // even when the runner outlives the operation.
                        thread::spawn(move || {
                            let _ = running.child.wait();
                        });
                        return Err(error);
                    }
                };
                if exit.is_some() {
                    output.installation.reaped();
                    exited_at = Some(Instant::now());
                }
            }
            if lines.is_empty()
                && exited_at.is_some_and(|time| time.elapsed() > Duration::from_secs(1))
            {
                break;
            }
            if disconnected && exit.is_none() {
                thread::sleep(Duration::from_millis(60));
            }
        }
        Ok(RunReport {
            exit: exit.unwrap(),
            pid,
            started,
            unknown_prepare,
            compatibility_mode: false,
            diagnostics,
        })
    }
}

#[test]
fn a_cancelled_reservation_does_not_cancel_the_next_operation() {
    let runner = Runner::default();
    let guard = runner.reserve(Kind::Shaders).unwrap();
    assert!(runner.reserve(Kind::Play).is_err());
    runner.stop().unwrap();
    assert!(runner.check_cancelled().is_err());
    assert!(runner.busy());
    drop(guard);
    runner.stop().unwrap();
    let _next = runner.reserve(Kind::Play).unwrap();
    assert!(runner.check_cancelled().is_ok());
}

#[test]
fn terminal_event_precedes_release_even_after_stop() {
    let runner = Runner::default();
    for cancelled in [false, true] {
        let guard = runner.reserve(Kind::Play).unwrap();
        let mut status = Status::starting(Kind::Play);
        if cancelled {
            runner.stop().unwrap();
        }
        status.cancelled = runner.active.lock().unwrap().cancelled;
        let mut events = Vec::new();
        guard.finish(status, "finished".into(), |s| {
            assert!(runner.busy());
            assert!(runner.reserve(Kind::Shaders).is_err());
            events.push(serde_json::to_value(s).unwrap());
        });
        assert!(!runner.busy());
        assert_eq!(events.len(), 1);
        assert_eq!(events[0]["active"], false);
        assert_eq!(events[0]["cancelled"], cancelled);
        assert_eq!(events[0]["message"], "finished");
    }
}
