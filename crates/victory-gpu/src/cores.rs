//! Which processors our own threads run on, where a processor has two kinds
//! of cores. `cpu_sets` and `keep_on_fast_cores` are fxceless/victory-fork's
//! (`framelog.rs`, commit 0b0074e0, GPL-3.0-or-later, as this).

/// The system's processor sets of group 0: each one's id and its efficiency
/// class (higher is faster).
fn cpu_sets() -> Vec<(u32, u8)> {
    cpu_set_records().into_iter().map(|(id, class, _)| (id, class)).collect()
}

/// [`cpu_sets`] with the core each set is on (`CoreIndex`: the sets of one
/// core, its logical processors, share it).
fn cpu_set_records() -> Vec<(u32, u8, u8)> {
    use windows_sys::Win32::System::SystemInformation::{GetSystemCpuSetInformation, SYSTEM_CPU_SET_INFORMATION};
    use windows_sys::Win32::System::Threading::GetCurrentProcess;
    let mut bytes = 0u32;
    // SAFETY: a size query, then the call into a buffer of that size.
    unsafe { GetSystemCpuSetInformation(std::ptr::null_mut(), 0, &mut bytes, GetCurrentProcess(), 0) };
    let mut buffer = vec![0u64; (bytes as usize).div_ceil(8).max(1)];
    // SAFETY: as above; the buffer holds `bytes` bytes, aligned for the records.
    let ok = unsafe { GetSystemCpuSetInformation(buffer.as_mut_ptr().cast(), bytes, &mut bytes, GetCurrentProcess(), 0) };
    let mut sets = Vec::new();
    let mut at = 0usize;
    while ok != 0 && at + size_of::<SYSTEM_CPU_SET_INFORMATION>() <= bytes as usize {
        // SAFETY: a record inside the buffer; each says its own size.
        let info = unsafe { &*(buffer.as_ptr().cast::<u8>().add(at).cast::<SYSTEM_CPU_SET_INFORMATION>()) };
        if info.Size == 0 {
            break;
        }
        // SAFETY: the record's type is CpuSet (the only one there is).
        let set = unsafe { &info.Anonymous.CpuSet };
        if set.Group == 0 {
            sets.push((set.Id, set.EfficiencyClass, set.CoreIndex));
        }
        at += info.Size as usize;
    }
    sets
}

/// The sets of the fastest class, if there are slower ones too.
fn fast_of(sets: &[(u32, u8)]) -> Vec<u32> {
    let best = sets.iter().map(|c| c.1).max().unwrap_or(0);
    let fast: Vec<u32> = sets.iter().filter(|c| c.1 == best).map(|c| c.0).collect();
    if fast.len() == sets.len() { Vec::new() } else { fast }
}

/// `VICTORY_FAST_CORES`: 0: no thread asks; 1: the threads a frame waits for
/// one by one; 2 (the default): the threads they share their work with too;
/// 3: those that work beside the rest as well (lists translated, descriptors
/// made): more threads by then than the fast cores run at a time, while the
/// slow ones stood idle.
fn stage() -> u32 {
    static STAGE: std::sync::OnceLock<u32> = std::sync::OnceLock::new();
    *STAGE.get_or_init(|| std::env::var("VICTORY_FAST_CORES").ok().and_then(|v| v.trim().parse().ok()).unwrap_or(2))
}

/// Asks the system to run the calling thread, which a frame waits for, on
/// the fast cores only, where the processor has two kinds. That fork's submit
/// thread was found on a slow one in 1,529 looks of 24,021. (A selection of
/// processors is a preference the scheduler keeps unless nothing of it is
/// free.) The title's threads are not asked for.
pub(crate) fn keep_on_fast_cores(what: &str) {
    ask(what, 1);
}

/// [`keep_on_fast_cores`] for one of the threads a submission's preparing or
/// a landing shares its work with.
pub(crate) fn keep_helper_on_fast_cores(what: &str) {
    ask(what, 2);
}

/// [`keep_on_fast_cores`] for one of many threads whose work is ahead of what
/// a frame waits for.
pub(crate) fn keep_many_on_fast_cores(what: &str) {
    ask(what, 3);
}

/// The priority our own threads that a frame waits for, and those they share
/// their work with, run at (`VICTORY_HELPER_PRIORITY=<n>`, a thread priority
/// from -2 to 2; not given: as made, normal, the submitting thread above
/// normal). A frame's timeline in the first gameplay area (run timeline,
/// 2026-11-26) had such threads woken and not running yet for 4-11 ms of its
/// chain: the listing threads up to 5.4 ms at a time, while the title's own
/// workers held every processor.
fn helper_priority() -> Option<i32> {
    static PRIORITY: std::sync::OnceLock<Option<i32>> = std::sync::OnceLock::new();
    *PRIORITY.get_or_init(|| {
        std::env::var("VICTORY_HELPER_PRIORITY").ok().and_then(|v| v.trim().parse::<i32>().ok()).map(|p| p.clamp(-2, 2))
    })
}

fn ask(what: &str, from: u32) {
    use windows_sys::Win32::System::Threading::{GetCurrentThread, SetThreadPriority, SetThreadSelectedCpuSets};
    if let Some(priority) = helper_priority() {
        // SAFETY: this thread's own priority.
        let set = unsafe { SetThreadPriority(GetCurrentThread(), priority) } != 0;
        tracing::debug!(what, priority, set, "the thread's priority (VICTORY_HELPER_PRIORITY)");
    }
    if stage() < from {
        return;
    }
    static FAST: std::sync::OnceLock<(Vec<u32>, usize)> = std::sync::OnceLock::new();
    let (fast, of) = FAST.get_or_init(|| {
        let sets = cpu_sets();
        (fast_of(&sets), sets.len())
    });
    // All alike (or nothing known): nothing to ask for.
    if fast.is_empty() {
        return;
    }
    // SAFETY: our own thread and a list of the system's own set ids.
    let ok = unsafe { SetThreadSelectedCpuSets(GetCurrentThread(), fast.as_ptr(), fast.len() as u32) };
    if ok == 0 {
        tracing::warn!(what, error = %std::io::Error::last_os_error(), "the thread could not be kept on the fast cores");
    } else {
        tracing::info!(what, fast = fast.len(), of, "the thread is kept on the fast cores (VICTORY_FAST_CORES=0: not)");
    }
}

/// The distinct cores among `cores` (each set's `CoreIndex`); `None` if
/// nothing is known.
fn count_cores(cores: impl IntoIterator<Item = u8>) -> Option<usize> {
    let mut seen = [false; 256];
    for core in cores {
        seen[usize::from(core)] = true;
    }
    let n = seen.iter().filter(|&&s| s).count();
    (n > 0).then_some(n)
}

/// The logical processors the process may run on.
fn logical() -> usize {
    std::thread::available_parallelism().map_or(1, |n| n.get())
}

/// The processor's cores (group 0's distinct cores; if the system does not
/// say, half the logical processors), 1 at least. Read once.
pub fn physical_cores() -> usize {
    static CORES: std::sync::OnceLock<usize> = std::sync::OnceLock::new();
    *CORES.get_or_init(|| {
        count_cores(cpu_set_records().into_iter().map(|(_, _, core)| core)).unwrap_or_else(|| logical() / 2).max(1)
    })
}

/// How many threads of ours the pools that scale with the processor get
/// when they follow its cores ([`core_plan`]), and from what.
#[derive(Clone, Copy, Debug)]
pub struct CorePlan {
    /// The processor's cores ([`physical_cores`]).
    pub physical: usize,
    /// Its logical processors (what the pools are sized by otherwise).
    pub logical: usize,
    /// DirectStorage workers: one per core, 4 to 16.
    pub storage_workers: usize,
    /// Pipeline makers: one per two cores, 2 to 8.
    pub pipeline_workers: usize,
}

fn plan_for(physical: usize, logical: usize) -> CorePlan {
    CorePlan {
        physical,
        logical,
        storage_workers: physical.clamp(4, 16),
        pipeline_workers: (physical / 2).clamp(2, 8),
    }
}

/// The pools' counts by the processor's cores (`VICTORY_CORE_PLAN=1`; not
/// given or 0: none, the pools are sized by the logical processors as
/// before). On 8 cores and 16 logical processors (the Ryzen 7 8700F of the
/// 2026-12-02 log, which froze for seconds at a time) the logical count gave
/// 16 DirectStorage workers and 8 pipeline makers, beside 8 list translators
/// and the title's own threads; the plan gives 8 and 4 there. A count a
/// pool's own switch gives still wins. Worked out and said once.
pub fn core_plan() -> Option<CorePlan> {
    static PLAN: std::sync::OnceLock<Option<CorePlan>> = std::sync::OnceLock::new();
    *PLAN.get_or_init(|| {
        if std::env::var_os("VICTORY_CORE_PLAN").is_none_or(|v| v != "1") {
            return None;
        }
        let plan = plan_for(physical_cores(), logical());
        tracing::info!(
            physical = plan.physical,
            logical = plan.logical,
            storage_workers = plan.storage_workers,
            pipeline_workers = plan.pipeline_workers,
            "threads of ours by the processor's cores (VICTORY_CORE_PLAN=1; 0: by its logical processors, as before; \
             VICTORY_DSTORAGE_WORKERS and VICTORY_PIPELINE_WORKERS still win)"
        );
        Some(plan)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_core_plan_gives_storage_a_core_each_and_pipelines_half() {
        let plan = plan_for(8, 16);
        assert_eq!((plan.physical, plan.logical, plan.storage_workers, plan.pipeline_workers), (8, 16, 8, 4));
        let small = plan_for(2, 4);
        assert_eq!((small.storage_workers, small.pipeline_workers), (4, 2));
        let one = plan_for(1, 1);
        assert_eq!((one.storage_workers, one.pipeline_workers), (4, 2));
        let big = plan_for(64, 128);
        assert_eq!((big.storage_workers, big.pipeline_workers), (16, 8));
        assert_eq!(plan_for(12, 24).pipeline_workers, 6);
    }

    #[test]
    fn cores_are_counted_once_each() {
        assert_eq!(count_cores([0, 0, 1, 1, 2, 2, 3, 3]), Some(4));
        assert_eq!(count_cores([0, 2, 4, 6]), Some(4));
        assert_eq!(count_cores([255, 0]), Some(2));
        assert_eq!(count_cores([]), None);
        assert!(physical_cores() >= 1);
    }

    #[test]
    fn the_fast_cores_are_those_of_the_best_class_if_there_is_a_worse_one() {
        assert_eq!(fast_of(&[(256, 1), (257, 1), (258, 0)]), [256, 257]);
        assert!(fast_of(&[(256, 0), (257, 0)]).is_empty());
        assert!(fast_of(&[]).is_empty());
        assert!(!cpu_sets().is_empty());
        std::thread::spawn(|| keep_on_fast_cores("test")).join().unwrap();
    }
}
