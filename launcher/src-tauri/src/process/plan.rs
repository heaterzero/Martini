use super::*;

// Older runtimes accept these Full and Fast spellings too. Balanced needs
// a newer runtime and must never silently run a different preparation mode.
pub(super) fn prepare_args(mode: &str) -> &'static [&'static str] {
    match mode {
        "fast" => &[],
        "balanced" => &["--prepare-mode", "balanced"],
        _ => &["--pipelines"],
    }
}

pub(super) fn append_action_args(
    child: &mut Command,
    config: &Config,
    kind: Kind,
    translate: bool,
) {
    match kind {
        Kind::Play => {} // Already built by prepare_command.
        Kind::Shaders => {
            crate::platform::prepare(child, config, translate);
            child.args(prepare_args(&config.launch.prepare_mode));
        }
        Kind::Profile => {
            child.arg("nvprofile");
        }
    }
}

pub(super) fn unsupported_preparation(lower: &str) -> bool {
    (lower.contains("--prepare-mode") && lower.contains("unexpected argument"))
        || (lower.contains("prepare-shaders")
            && (lower.contains("unrecognized subcommand")
                || lower.contains("unknown command")
                || lower.contains("unexpected argument")
                || lower.contains("unknown subcommand")))
}

// A portable config may have been created on an RTX machine. Only
// change this launch, preserving the saved choices for that PC.
pub(super) fn configure_for_vendor(
    config: &mut Config,
    kind: Kind,
    vendor_id: Option<u32>,
) -> Result<bool> {
    let nvidia = vendor_id == Some(0x10de);
    ensure!(
        kind != Kind::Profile || nvidia,
        "NVIDIA profile requires an NVIDIA GPU."
    );
    if !nvidia {
        config.launch.use_mfg_unlocker = false;
        config.launch.dlss_int8 = "off".into();
        config.launch.dlss_preset = DEFAULT.into();
    }
    Ok(nvidia)
}

pub(super) fn planned(
    ctx: &LaunchContext,
    config: &Config,
    root: &Path,
    kind: Kind,
    translate: bool,
) -> Result<Command> {
    let warp = ctx.warp();
    let create = |write| -> Result<Command> {
        let mut child = build(ctx, config, root, kind, warp.as_deref(), write)?;
        append_action_args(&mut child, config, kind, translate);
        Ok(child)
    };
    if crate::platform::WRAPPED {
        let dry = create(false)?;
        ctx.preflight(&dry, false)?;
        if kind == Kind::Shaders {
            return Ok(dry);
        }
    }
    create(true)
}

/// Derive Wine policy on a launch snapshot only.
pub(super) fn wine_plan(config: &mut Config, hardware: &crate::hardware::Hardware, base: &Path, root: &Path, kind: Kind, changes: &Values) -> Result<()> {
    if crate::platform::WRAPPED {
        ensure!(std::env::var_os("VODKA_DEV18_GRAPHICS_TRIAL").is_none(), "Wine graphics trials require native Windows");
        config.launch.performance_mode = "manual".into();
        return Ok(());
    }
        if std::env::var("LARP_DEV14_ENABLE_AUTO").as_deref() == Ok("0") {
            config.launch.performance_mode = "manual".into();
        }
        if kind == Kind::Play {
            let nr = changes.get("neural_rendering").cloned().or_else(||
                crate::settings::load_effective(&config.paths.data_dir).ok()
                    .and_then(|values| values.get("neural_rendering").cloned()));
            if nr.as_deref() == Some("on") {
                ensure!(std::env::var_os("VODKA_DEV18_GRAPHICS_TRIAL").is_none(), "Disable Neural Rendering before a Wine graphics trial.");
                // NR is an explicit upstream choice. Preserve it without running
                // the older adaptive scaler or learning from an incompatible path.
                config.launch.performance_mode = "manual".into();
                config.launch.auto_plan = None;
                return Ok(());
            }
        }
        if kind != Kind::Profile {
            config.launch.apply_performance_mode(hardware.logical_cores);
            if kind == Kind::Play {
                let pixels = config.launch.resolution.split_once('x').and_then(|(w,h)| w.parse::<u64>().ok()?.checked_mul(h.parse().ok()?))
                    .or_else(|| Some(u64::from(hardware.display_width?) * u64::from(hardware.display_height?)));
                let mut plan = crate::auto_profile::seed(&config.launch.performance_mode, hardware.vram_bytes.map(|n| n as u64), hardware.budget_bytes, pixels);
                if let Ok(request) = std::env::var("VODKA_DEV18_GRAPHICS_TRIAL") {
                    let p = plan.as_mut().context("Dev18 graphics trials require Automatic, Quality, Balanced or Performance")?;
                    // A trial must be the only external graphics/worker experiment.
                    ensure!(!std::env::vars_os().any(|(k,_)| {
                        let k = k.to_string_lossy().to_ascii_uppercase();
                        (k.starts_with("LARP_") || k.starts_with("VODKA_")) && k != "VODKA_DEV18_GRAPHICS_TRIAL"
                    }), "Remove other LARP_/VODKA_ overrides for a Dev18 graphics trial.");
                    let mut trial_config = config.clone();
                    trial_config.launch.dlss_int8 = "off".into();
                    // Freeze voluntary quality changes; the emergency memory recovery stays enabled.
                    trial_config.launch.adaptive_quality = false;
                    trial_config.launch.frame_timing = true;
                    let context = crate::auto_profile::graphics_context(&trial_config,hardware,p,root,pixels,changes);
                    let eligible = |trial: crate::auto_profile::GraphicsTrial| trial.eligible(hardware.vendor_id,hardware.vram_bytes.map(|v|v as u64),hardware.budget_bytes,hardware.ram_bytes,pixels);
                    let selected = if request == "auto" {
                        context.as_ref().and_then(|c| crate::auto_profile::calibrated_choice(base,c,p.target)).filter(|&t|eligible(t))
                    } else {
                        let trial = crate::auto_profile::GraphicsTrial::parse(&request)
                            .context("Unknown Dev18 graphics trial; see STABILITY-DEV18.md")?;
                        ensure!(context.is_some() && eligible(trial), "Dev18 trial requires known matching hardware, release and runtime fingerprint; remove the trial variable to return to ordinary Automatic.");
                        Some(trial)
                    };
                    if let Some(trial) = selected {
                        if trial == crate::auto_profile::GraphicsTrial::SeriesX { p.console = "series-x"; }
                        p.trial = Some(trial);
                        p.trial_context = context;
                        *config = trial_config;
                    }
                } else if let Some(p) = &mut plan {
                    p.learning = crate::auto_profile::learning(base, config, hardware, p, root, pixels, changes);
                }
                config.launch.auto_plan = plan;
                if let Some(plan) = &config.launch.auto_plan {
                    config.launch.console = plan.console.into();
                    if let Some(cores) = hardware.physical_cores {
                        let fast = hardware.efficiency_classes.as_ref().and_then(|c| c.last()).map_or(cores, |(_, n)| *n);
                        config.launch.translator_workers = fast.min(cores).min(hardware.logical_cores).clamp(1, 8).to_string();
                    }
                    config.launch.anisotropy_floor = plan.anisotropy.into();
                    config.launch.use_mfg_unlocker = false;
                }
            }
        }
    Ok(())
}
