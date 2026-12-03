use super::*;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
use std::sync::mpsc::channel;
use std::sync::{Arc, Condvar, Mutex};
use windows_sys::Win32::System::Threading::{GetCurrentProcessId, GetCurrentThreadId};

// --- switches ------------------------------------------------------------------

fn switches_of(pairs: &'static [(&'static str, &'static str)]) -> Switches {
    Switches::read_with(|name| pairs.iter().find(|p| p.0 == name).map(|p| p.1.to_owned()))
}

#[test]
fn the_switches_have_their_defaults_and_are_clamped() {
    let defaults = Switches { watch: true, stall_ms: 100, report_ms: 250, sample_ms: 20, ip: true, reports: 20 };
    assert_eq!(switches_of(&[]), defaults);
    let low = switches_of(&[
        ("VICTORY_STALL_WATCH", "0"),
        ("VICTORY_STALL_MS", "1"),
        ("VICTORY_STALL_REPORT_MS", "5"),
        ("VICTORY_STALL_SAMPLE_MS", "0"),
        ("VICTORY_STALL_IP", " 0 "),
        ("VICTORY_STALL_REPORTS", "0"),
    ]);
    assert_eq!(low, Switches { watch: false, stall_ms: 20, report_ms: 50, sample_ms: 5, ip: false, reports: 1 });
    let high = switches_of(&[
        ("VICTORY_STALL_WATCH", "1"),
        ("VICTORY_STALL_MS", "99999"),
        ("VICTORY_STALL_REPORT_MS", "999999"),
        ("VICTORY_STALL_SAMPLE_MS", "1000"),
        ("VICTORY_STALL_REPORTS", "500"),
    ]);
    assert_eq!(high, Switches { watch: true, stall_ms: 10_000, report_ms: 60_000, sample_ms: 200, ip: true, reports: 120 });
    // Not a number: the default.
    let junk = switches_of(&[("VICTORY_STALL_MS", "-5"), ("VICTORY_STALL_SAMPLE_MS", "fast")]);
    assert_eq!((junk.stall_ms, junk.sample_ms), (100, 20));
}

// --- states, classes, groups -----------------------------------------------------

#[test]
fn states_and_wait_reasons_fall_in_their_buckets() {
    assert_eq!(bucket(RUNNING, 37), Bucket::Running);
    for state in [READY, STANDBY, DEFERRED_READY] {
        assert_eq!(bucket(state, 37), Bucket::Ready);
    }
    assert_eq!(bucket(TRANSITION, 0), Bucket::Paging);
    let expect = [
        (Bucket::Paging, &[1, 2, 8, 9, 18, 19][..]),
        (Bucket::Objects, &[0, 6, 13, 15, 16, 17]),
        (Bucket::Sleeping, &[4, 11]),
        (Bucket::Locks, &[21, 27, 28, 29, 34, 35, 37]),
        (Bucket::Other, &[3, 5, 7, 10, 12, 14, 20, 36, 41, 42, 99]),
    ];
    for (want, reasons) in expect {
        for &reason in reasons {
            let name = WAIT_REASONS.get(reason as usize).copied().unwrap_or("beyond");
            assert_eq!(bucket(WAITING, reason), want, "{name}");
        }
    }
    // Initialized, Terminated, WaitingForProcessInSwap.
    for state in [0, 4, 9] {
        assert_eq!(bucket(state, 0), Bucket::Other);
    }
    // The names are Windows' own, by number (KWAIT_REASON).
    let named = [
        (0, "Executive"),
        (4, "DelayExecution"),
        (9, "WrPageIn"),
        (11, "WrDelayExecution"),
        (13, "WrUserRequest"),
        (15, "WrQueue"),
        (21, "WrKeyedEvent"),
        (37, "WrAlertByThreadId"),
        (41, "WrMdlCache"),
    ];
    for (at, name) in named {
        assert_eq!(WAIT_REASONS[at], name);
    }
    assert_eq!(reason::WR_ALERT_BY_THREAD_ID, 37);
}

#[test]
fn modules_are_told_apart_by_name_and_place() {
    use ModuleKind as M;
    let kinds = [
        (r"C:\Games\Title\cache\victory-image-0011223344556677.dll", M::Title),
        (r"C:\Windows\System32\ucrtbase.dll", M::Ucrt),
        (r"C:\WINDOWS\SYSTEM32\ntdll.dll", M::Ntdll),
        (r"C:\WINDOWS\System32\KERNELBASE.dll", M::Kernel),
        (r"C:\WINDOWS\System32\KERNEL32.DLL", M::Kernel),
        (r"C:\Games\Title\D3D12\D3D12Core.dll", M::D3d),
        (r"C:\WINDOWS\SYSTEM32\d3d12.dll", M::D3d),
        (r"C:\WINDOWS\SYSTEM32\dxgi.dll", M::D3d),
        (r"C:\WINDOWS\System32\DriverStore\FileRepository\nv_dispi.inf_amd64_1\nvwgf2umx.dll", M::Driver),
        (r"C:\WINDOWS\System32\DriverStore\FileRepository\u0123.inf_amd64\B0123\amdxx64.dll", M::Driver),
        (r"C:\WINDOWS\SYSTEM32\nvapi64.dll", M::Driver),
        (r"C:\WINDOWS\SYSTEM32\igd10iumd64.dll", M::Driver),
        (r"C:\WINDOWS\SYSTEM32\XAudio2_9.dll", M::Other),
        (r"C:\Streamline\sl.interposer.dll", M::Other),
    ];
    for (path, kind) in kinds {
        assert_eq!(module_kind(path, false), kind, "{path}");
    }
    assert_eq!(module_kind(r"C:\foxhound\victory.exe", true), M::Exe);
}

#[test]
fn threads_are_put_in_classes_by_name_then_by_where_they_start() {
    use ModuleKind as M;
    // Ours by name, wherever they start.
    for name in ["victory-list-3", "victory-submit", "victory XMA decoder", "dstorage 12", "mapping 0", "hid-pad"] {
        assert_eq!(class_of(name, Some(M::Exe)), Class::Ours, "{name}");
        assert_eq!(class_of(name, None), Class::Ours, "{name}");
        assert!(named_ours(name));
    }
    // The title's main thread is a Rust thread of ours that runs the title;
    // so are the threads that run its XAsync callbacks.
    assert_eq!(class_of("title-main", Some(M::Exe)), Class::Title);
    assert!(!named_ours("title-main"));
    assert_eq!(class_of("title-xasync", Some(M::Exe)), Class::Title);
    assert!(!named_ours(crate::modules::xasync::TITLE_THREAD));
    // By start.
    let starts = [
        (Some(M::Title), Class::Title),
        (Some(M::Ucrt), Class::Title),
        (Some(M::Exe), Class::Ours),
        (Some(M::Driver), Class::Driver),
        (Some(M::D3d), Class::D3d),
        (Some(M::Ntdll), Class::Pool),
        (Some(M::Kernel), Class::Other),
        (Some(M::Other), Class::Other),
        (None, Class::Other),
    ];
    for (start, class) in starts {
        assert_eq!(class_of("", start), class, "{start:?}");
    }
    // A title thread's own name changes nothing.
    assert_eq!(class_of("RenderThread", Some(M::Title)), Class::Title);
    // Groups: the name without its number.
    let groups = [
        ("victory-list-12", "victory-list"),
        ("victory-list-3", "victory-list"),
        ("dstorage 3", "dstorage"),
        ("victory-submit", "victory-submit"),
        ("uploads ahead 2", "uploads ahead"),
        ("", "unnamed"),
        ("42", "unnamed"),
    ];
    for (name, group) in groups {
        assert_eq!(group_of(name), group, "{name}");
    }
    // A role makes a thread the title's unless its name says it is ours.
    let known = Known { tid: 1, created: 1, class: Class::Ours, named: false, group: 0, cpu: 0, seen: 0 };
    assert_eq!(known.effective(true), Class::Title);
    assert_eq!(known.effective(false), Class::Ours);
    assert_eq!(Known { named: true, ..known }.effective(true), Class::Ours);
    assert_eq!(Class::ALL.map(|c| c as usize), [0, 1, 2, 3, 4, 5]);
}

#[test]
fn a_thread_counts_in_one_class_in_every_snapshot_and_a_new_one_in_none() {
    // An unnamed thread of ours that runs the title's work (an xasync worker,
    // say) is the title's whenever it has a role: the same in the line a
    // second as in a stall's samples.
    let known = Known { tid: 1, created: 1, class: Class::Ours, named: false, group: 0, cpu: 0, seen: 0 };
    assert_eq!(class_at(Some(&known), true), Some(Class::Title));
    assert_eq!(class_at(Some(&known), false), Some(Class::Ours));
    let pool = Known { class: Class::Pool, ..known };
    assert_eq!(class_at(Some(&pool), true), Some(Class::Title));
    // Named ours: a role changes nothing.
    assert_eq!(class_at(Some(&Known { named: true, ..known }), true), Some(Class::Ours));
    // First seen in a stall: the title's with a role, else in no class (it is
    // counted as new, not as "other").
    assert_eq!(class_at(None, true), Some(Class::Title));
    assert_eq!(class_at(None, false), None);
}

fn row(tid: u32, created: u64, cpu: u64) -> ThreadRow {
    ThreadRow { tid, kernel: cpu, user: cpu, created, state: WAITING, wait_reason: reason::WR_ALERT_BY_THREAD_ID }
}

#[test]
fn a_thread_is_classified_once_and_again_when_its_id_is_used_again() {
    let mut threads = Threads::new();
    let mut asked = Vec::new();
    let mut classify = |tid: u32| {
        asked.push(tid);
        let ours = tid == 7;
        Classified {
            class: if ours { Class::Ours } else { Class::Title },
            named: ours,
            group: if ours { "victory-list".to_owned() } else { "unnamed".to_owned() },
        }
    };
    // The first snapshot classifies and credits nothing (no time before it).
    let a = threads.account(&row(9, 100, 10), 1, Some(&mut classify), false).unwrap();
    assert_eq!((a.known.class, a.cpu), (Class::Title, 0));
    let b = threads.account(&row(7, 100, 5), 1, Some(&mut classify), false).unwrap();
    assert_eq!((b.known.class, b.known.named, b.known.group), (Class::Ours, true, 0));
    assert_eq!(threads.groups, ["victory-list"]);
    // The next: the CPU time since, nothing classified again.
    let a = threads.account(&row(9, 100, 25), 2, Some(&mut classify), true).unwrap();
    assert_eq!((a.known.class, a.cpu), (Class::Title, 30));
    let b = threads.account(&row(7, 100, 5), 2, None, true).unwrap();
    assert_eq!(b.cpu, 0);
    // In a stall a new thread is not added.
    assert!(threads.account(&row(11, 300, 1), 3, None, true).is_none());
    assert_eq!(threads.list.len(), 2);
    // Id 9 used again by a thread created later: classified again, its whole time credited.
    let c = threads.account(&row(9, 500, 2), 4, Some(&mut classify), true).unwrap();
    assert_eq!((c.known.created, c.cpu), (500, 4));
    assert_eq!(asked, [9, 7, 9]);
    // Threads a snapshot did not see are forgotten.
    threads.forget_gone(4);
    assert_eq!(threads.list.iter().map(|k| k.tid).collect::<Vec<_>>(), [9]);
}

#[test]
fn groups_beyond_the_table_share_its_last_place() {
    let mut threads = Threads::new();
    for i in 0..GROUPS + 10 {
        let at = threads.group(&format!("pool {i} x"));
        assert_eq!(usize::from(at), i.min(GROUPS - 1));
    }
    assert_eq!(threads.group("pool 3 x"), 3);
    assert_eq!(threads.groups.len(), GROUPS);
    assert_eq!(threads.groups[GROUPS - 1], "other names");
}

// --- the snapshot parser -----------------------------------------------------------------

fn put32(bytes: &mut [u8], at: usize, value: u32) {
    bytes[at..at + 4].copy_from_slice(&value.to_le_bytes());
}

fn put64(bytes: &mut [u8], at: usize, value: u64) {
    bytes[at..at + 8].copy_from_slice(&value.to_le_bytes());
}

/// A SYSTEM_PROCESS_INFORMATION entry as the system lays it out (x64), at the
/// offsets of its documented and hidden fields, its threads after it and
/// `tail` bytes more (the image name the system puts there).
fn process_entry(pid: u64, hard: u32, page: u32, threads: &[ThreadRow], claimed: u32, tail: usize) -> Vec<u8> {
    let mut entry = vec![0u8; 0x100 + threads.len() * 0x50 + tail];
    put32(&mut entry, 0x04, claimed);
    put32(&mut entry, 0x10, hard);
    put64(&mut entry, 0x50, pid);
    put32(&mut entry, 0x80, page);
    for (i, t) in threads.iter().enumerate() {
        let at = 0x100 + i * 0x50;
        put64(&mut entry, at, t.kernel);
        put64(&mut entry, at + 0x08, t.user);
        put64(&mut entry, at + 0x10, t.created);
        put64(&mut entry, at + 0x20, 0x7ff0_1234_5678); // the kernel's start address
        put64(&mut entry, at + 0x28, pid);
        put64(&mut entry, at + 0x30, u64::from(t.tid));
        put32(&mut entry, at + 0x44, t.state);
        put32(&mut entry, at + 0x48, t.wait_reason);
    }
    entry
}

/// Entries chained by NextEntryOffset; the last has 0.
fn chained(entries: Vec<Vec<u8>>) -> Vec<u8> {
    let last = entries.len() - 1;
    let mut out = Vec::new();
    for (i, mut entry) in entries.into_iter().enumerate() {
        if i != last {
            let len = entry.len() as u32;
            put32(&mut entry, 0, len);
        }
        out.extend_from_slice(&entry);
    }
    out
}

#[test]
fn the_snapshot_is_read_at_the_layouts_offsets() {
    let ours = [
        ThreadRow { tid: 41, kernel: 100, user: 200, created: 5000, state: RUNNING, wait_reason: 0 },
        ThreadRow { tid: 42, kernel: 1, user: 2, created: 6000, state: WAITING, wait_reason: reason::WR_PAGE_IN },
        ThreadRow { tid: 43, kernel: 0, user: 0, created: 7000, state: TRANSITION, wait_reason: 0 },
    ];
    let other = [ThreadRow { tid: 8, kernel: 9, user: 9, created: 1, state: READY, wait_reason: 0 }];
    let buf = chained(vec![
        process_entry(0, 0, 0, &[], 0, 0x40),
        process_entry(4, 77, 88, &other, 1, 0x20),
        process_entry(1234, 1500, 90_000, &ours, 3, 0x30),
        process_entry(999, 1, 1, &other, 1, 0),
    ]);
    let view = find_process(&buf, 1234).expect("process 1234");
    assert_eq!((view.hard_faults, view.page_faults), (1500, 90_000));
    assert_eq!(view.threads().collect::<Vec<_>>(), ours);
    // The last entry (NextEntryOffset 0) is found too.
    let last = find_process(&buf, 999).expect("process 999");
    assert_eq!(last.threads().map(|t| t.tid).collect::<Vec<_>>(), [8]);
    assert!(find_process(&buf, 5).is_none());
    assert!(find_process(&[], 5).is_none());
    // A thread count beyond the entry's room reads only what is there.
    let lying = chained(vec![process_entry(7, 0, 0, &ours[..2], 50, 0), process_entry(8, 0, 0, &[], 0, 0)]);
    assert_eq!(find_process(&lying, 7).unwrap().threads().count(), 2);
    // A buffer cut short in an entry ends the walk.
    assert!(find_process(&buf[..0x180], 1234).is_none());
}

#[test]
fn an_images_size_is_read_from_its_header() {
    let mut header = vec![0u8; 4096];
    header[..2].copy_from_slice(b"MZ");
    put32(&mut header, 0x3C, 0xF0);
    header[0xF0..0xF4].copy_from_slice(b"PE\0\0");
    put32(&mut header, 0xF0 + 0x50, 0x0123_4000);
    assert_eq!(pe_size(&header), Some(0x0123_4000));
    let mut no_pe = header.clone();
    no_pe[0xF0] = b'X';
    assert_eq!(pe_size(&no_pe), None);
    let mut far = header.clone();
    put32(&mut far, 0x3C, 0x2000_0000);
    assert_eq!(pe_size(&far), None);
    assert_eq!(pe_size(b"MZ"), None);
}

// --- counting, limits, detection -------------------------------------------------------------

#[test]
fn a_tally_keeps_the_most_counted_and_counts_what_does_not_fit() {
    let mut tally: Tally<u64, 3> = Tally::new(0);
    for key in [5, 6, 5, 7, 5, 6, 8, 9] {
        tally.add(key);
    }
    assert_eq!(tally.top(2), [(5, 3), (6, 2)]);
    assert_eq!(tally.top(9), [(5, 3), (6, 2), (7, 1)]);
    assert_eq!(tally.missed, 2);
    // Pairs as keys ("called from" chains).
    let mut chains: Tally<[u64; 2], 2> = Tally::new([0; 2]);
    for chain in [[1, 2], [1, 3], [1, 2], [4, 0]] {
        chains.add(chain);
    }
    assert_eq!(chains.top(3), [([1, 2], 2), ([1, 3], 1)]);
    assert_eq!(chains.missed, 1);
    assert_eq!(percent(1, 3), 33);
    assert_eq!(percent(2, 3), 67);
    assert_eq!(percent(5, 0), 0);
    assert_eq!(age_us(0, 500), 0);
    assert_eq!(age_us(101, 500), 400);
    assert_eq!(age_us(900, 500), 0);
}

#[test]
fn reports_are_limited_per_minute_and_long_stalls_have_their_own_limit() {
    const S: u64 = 1_000_000;
    let mut limit = RateLimit::new();
    for at in [10, 11, 12] {
        assert!(limit.allow(at * S, 300_000, 3));
    }
    assert!(!limit.allow(13 * S, 300_000, 3), "three a minute");
    assert!(limit.allow(13 * S, 1_000_000, 3), "a stall of a second is reported anyway");
    assert!(!limit.allow(69 * S, 300_000, 3), "59 s after the first");
    assert!(limit.allow(70 * S + 1, 300_000, 3), "a minute after the first");
    // At most 60 long ones a minute.
    let mut limit = RateLimit::new();
    for i in 0..60 {
        assert!(limit.allow(i * 100_000 + 1, 2_000_000, 20));
    }
    assert!(!limit.allow(6_100_000, 2_000_000, 20));
    assert!(limit.allow(61 * S, 2_000_000, 20));
    // The short limit is at most 120 a minute.
    let mut limit = RateLimit::new();
    let allowed = (0..200u64).filter(|i| limit.allow(i * 1000 + 1, 100_000, 500)).count();
    assert_eq!(allowed, 120);
}

#[test]
fn a_stall_begins_after_the_gap_and_ends_at_the_next_present() {
    let mut detector = Detector::new(100_000);
    // Not armed before the first present.
    assert_eq!(detector.look(500_000, 0, 0), Look::Nothing);
    // The first present at 1 s (stamps are the clock plus one).
    assert_eq!(detector.look(1_000_000, 1, 1_000_001), Look::Nothing);
    assert_eq!(detector.look(1_099_000, 1, 1_000_001), Look::Nothing);
    assert_eq!(detector.look(1_100_000, 1, 1_000_001), Look::Begins { since: 1_000_001 });
    assert_eq!(detector.look(1_200_000, 1, 1_000_001), Look::Nothing, "begins once");
    // The title presents at 1.5 s.
    assert_eq!(detector.look(1_510_000, 2, 1_500_001), Look::Ends { took_us: 500_000 });
    assert_eq!(detector.look(1_550_000, 2, 1_500_001), Look::Nothing);
    assert_eq!(detector.look(1_600_000, 2, 1_500_001), Look::Begins { since: 1_500_001 });
    // The count moved but the stamp not yet: the present is now.
    assert_eq!(detector.look(2_000_000, 3, 1_500_001), Look::Ends { took_us: 500_000 });
    // Sampling slows after 5 s of a stall; stalls are counted by length.
    assert_eq!(period_us(20, 0), 20_000);
    assert_eq!(period_us(20, 4_999_999), 20_000);
    assert_eq!(period_us(20, 5_000_000), 200_000);
    assert_eq!(period_us(200, 9_000_000), 200_000);
    assert_eq!([100_000, 249_999, 250_000, 999_999, 1_000_000, 9_000_000].map(length_bucket), [0, 0, 1, 1, 2, 2]);
}

#[test]
fn near_a_stall_the_line_a_second_waits_on_nobody() {
    // VICTORY_STALL_MS=100: from 50 ms without a present nothing that may wait.
    assert!(quiet(false, 0, 9_000_000, 100), "before the first present");
    assert!(quiet(false, 1_000_001, 1_049_999, 100));
    assert!(!quiet(false, 1_000_001, 1_050_000, 100), "half a stall");
    assert!(!quiet(false, 1_000_001, 3_000_000, 100));
    assert!(!quiet(true, 1_000_001, 1_000_001, 100), "in a stall");
    assert!(quiet(false, 1_000_001, 1_000_001, 20));
    assert!(!quiet(false, 1_000_001, 1_010_000, 20));
}

#[test]
fn a_watchdog_held_up_for_a_stall_is_counted() {
    assert_eq!(held_up(None, 5_000_000, 100), None, "no look before");
    assert_eq!(held_up(Some(1_000_000), 1_010_000, 100), None, "a pass of 10 ms");
    assert_eq!(held_up(Some(1_000_000), 1_099_999, 100), None);
    assert_eq!(held_up(Some(1_000_000), 1_100_000, 100), Some(100_000));
    assert_eq!(held_up(Some(1_000_000), 4_000_000, 100), Some(3_000_000));
    assert_eq!(held_up(Some(1_000_000), 1_030_000, 20), Some(30_000));
    assert_eq!(held_up(Some(5_000_000), 1_000_000, 20), None, "a clock read out of order");
}

#[test]
fn a_wait_is_called_from_the_first_two_functions_in_the_title_or_our_exe() {
    let title = 0x1000..0x2000u64;
    let exe = 0x5000..0x6000u64;
    let inside = |w: u64| title.contains(&w) || exe.contains(&w);
    // Odd words are code, in functions 0x100 long; even ones are data.
    let function = |w: u64| (w % 2 == 1).then_some(w & !0xff);
    // A data pointer into the title (even) is passed over, and so is a word
    // outside the title and our exe (0x7777).
    assert_eq!(called_from(&[0x10, 0x1000, 0x7777, 0x1235, 0x5001], inside, function), Some([0x1200, 0x5000]));
    // A second word of the first function (std's lock wrapper, say) is not
    // its caller: the next function is.
    assert_eq!(called_from(&[0x5011, 0x5033, 0x50ff, 0x1301, 0x1401], inside, function), Some([0x5000, 0x1300]));
    // One function only.
    assert_eq!(called_from(&[0x10, 0x7777, 0x5001, 0x5003], inside, function), Some([0x5000, 0]));
    assert_eq!(called_from(&[0x10, 0x20, 0x1000], inside, function), None);
    assert_eq!(called_from(&[], inside, function), None);
}

// --- the report and the line a second ----------------------------------------------------------

fn context(at_us: u64) -> HostContext {
    HostContext {
        submissions_started: 100,
        submissions_finished: 98,
        submit_phase: "waiting for the card to run a submission",
        submit_since_us: at_us - 100_000 + 1,
        line_queued: 3,
        line_standing: "lists being translated",
        line_standing_since_us: at_us - 50_000 + 1,
        card_idle_since_us: at_us - 200_000 + 1,
        last_card_sent_us: at_us - 200_000 + 1,
        ..HostContext::default()
    }
}

/// A stall of 3.1 s seen at 10 s: the title paging, ours waiting.
fn synthetic() -> Box<Stall> {
    let mut stall = Box::new(Stall::EMPTY);
    stall.begin(9_900_001, 10_000_000, context(10_000_000));
    stall.samples = 150;
    stall.faults_then = (10, 1000);
    stall.faults_end = (1244, 57_000);
    stall.classes[Class::Title as usize] = ClassTally { states: [15, 15, 120, 0, 0, 0, 0], threads: 12, cpu: 4_000_000 };
    stall.classes[Class::Ours as usize] = ClassTally { states: [0, 0, 0, 40, 10, 50, 0], threads: 80, cpu: 4_200_000 };
    stall.classes[Class::Pool as usize] = ClassTally { states: [0, 0, 0, 1, 0, 0, 0], threads: 1, cpu: 0 };
    stall.groups[..4].copy_from_slice(&[3_000_000, 800_000, 400_000, 5_000]);
    let role = stall.role(42).unwrap();
    role.roles = PRESENTS | SUBMITS_LISTS;
    role.seen = 150;
    role.states[Bucket::Paging as usize] = 120;
    role.states[Bucket::Running as usize] = 30;
    role.waits[reason::WR_PAGE_IN as usize] = 120;
    role.labels[Activity::None as usize] = 120;
    role.labels[Activity::FrameWait as usize] = 30;
    role.ip_read = 100;
    for (place, times) in [(0x1000, 50), (0x9000, 30), (0x7000, 20)] {
        for _ in 0..times {
            role.places.add(place);
        }
    }
    for _ in 0..40 {
        role.called.add([0x2345, 0x6000]);
    }
    for _ in 0..10 {
        role.called.add([0x3000, 0]);
    }
    stall.role(43).unwrap().roles = WAITS_FOR_FRAMES;
    // Later samples: the card idle longer, the submitting thread still at it.
    let later = context(10_000_000);
    stall.note_host(&later, 12_000_000);
    stall.storage_waiting = 12;
    stall.storage_running = 4;
    stall.storage_oldest_us = 300_000;
    // Its 100 code reads suspended a thread 100 times (0.10.6.2.1).
    stall.suspensions = Suspensions { count: 100, total_ns: 3_400_000, longest_ns: 120_000, ..Suspensions::NONE };
    stall
}

fn naming_place(at: u64) -> String {
    if at < 0x8000 { format!("victory-image-0011.dll+{at:#x}") } else { format!("ntdll.dll+{at:#x}") }
}

fn naming_thread(tid: u32) -> String {
    if tid == 42 { "title-main".to_owned() } else { String::new() }
}

fn groups() -> Vec<String> {
    ["victory-list", "dstorage", "victory-submit", "victory-ask"].map(String::from).to_vec()
}

#[test]
fn a_report_is_at_most_eight_lines_of_what_the_stall_held() {
    let stall = synthetic();
    let s = switches_of(&[]);
    let groups = groups();
    let naming = Naming { thread: &naming_thread, place: &naming_place, groups: &groups };
    let lines = report_lines(&stall, 3_134_400, 2, &s, &naming);
    assert_eq!(lines.len(), 5);
    assert!(lines.iter().all(|l| l.starts_with("stall: ") && !l.contains('\n')), "{lines:#?}");
    assert_eq!(
        lines[0],
        "stall: 3134 ms without a title present, 150 samples every 20 ms; the process had 1234 hard faults and 56000 \
         page faults meanwhile; 2 stalls not reported since the last report (VICTORY_STALL_REPORTS=20 a minute under 1 s); \
         threads suspended 100 times, 3.4 ms in all (longest 120 us, average 34 us)"
    );
    assert_eq!(
        lines[1],
        "stall: share of thread samples running/ready/paging/waiting on objects/sleeping/locks/other, CPU ms: the \
         title (12 threads) 10/10/80/0/0/0/0% 400 ms; ours (80 threads) 0/0/0/40/10/50/0% 420 ms (victory-list 300, dstorage 80, \
         victory-submit 40); thread pool (1 threads) 0/0/0/100/0/0/0% 0 ms"
    );
    assert_eq!(
        lines[2],
        "stall: thread 42 title-main (presents, submits lists): paging 80%, running 20%; waits WrPageIn 80%; labels no \
         label 80%, FrameWait 20%; code victory-image-0011.dll+0x1000 50%, ntdll.dll+0x9000 30%, \
         victory-image-0011.dll+0x7000 20%; called from victory-image-0011.dll+0x2345 < victory-image-0011.dll+0x6000 \
         40%, victory-image-0011.dll+0x3000 10%"
    );
    assert_eq!(
        lines[3],
        "stall: thread 43 (waits for frames): not in the samples (it had ended, or the snapshots were lost)"
    );
    assert_eq!(
        lines[4],
        "stall: at the start the submitting thread was waiting for the card to run a submission for 100 ms, our line \
         held 3 and stood at lists being translated for 50 ms, the card idle for 200 ms; longest seen: waiting for the \
         card to run a submission 2100 ms, our line at lists being translated 2050 ms, the card idle 2200 ms; \
         DirectStorage at most 12 waiting and 4 running, the oldest request 300 ms; pipelines being made at most 0; \
         submissions begun/finished 100/98 at the start, 100/98 at the last sample"
    );
}

/// Labels of threads without a role (a streaming thread waiting for room in
/// DirectStorage, threads mapping memory) end the host line: the most at
/// one sample and the longest; a role thread's label stays on its own line.
#[test]
fn labels_of_threads_without_a_role_end_the_host_line() {
    let mut stall = synthetic();
    let roles = [(42, Role::Presents), (43, Role::WaitsForFrame)];
    let slot = |tid, activity: Activity, since_us| Slot { tid, activity: activity as u8, since_us };
    stall.note_others(
        &[
            slot(42, Activity::FrameWait, 10_900_001),
            slot(77, Activity::StorageLaneFull, 8_100_001),
            slot(78, Activity::MapMemory, 10_990_001),
            slot(79, Activity::None, 0),
        ],
        &roles,
        11_000_000,
    );
    stall.note_others(
        &[
            slot(77, Activity::StorageLaneFull, 8_100_001),
            slot(78, Activity::MapMemory, 11_010_001),
            slot(80, Activity::MapMemory, 11_000_001),
        ],
        &roles,
        11_020_000,
    );
    let line = host_line(&stall);
    assert!(
        line.ends_with(
            "100/98 at the last sample; threads without a role in our calls: StorageLaneFull (at most 1 at once, the \
             longest 2920 ms), MapMemory (at most 2 at once, the longest 20 ms)"
        ),
        "{line}"
    );
    assert!(!host_line(&synthetic()).contains("without a role"));
}

#[test]
fn a_report_shows_five_role_threads_and_says_when_reading_code_is_off() {
    let mut stall = synthetic();
    for tid in 50..60 {
        if let Some(role) = stall.role(tid) {
            role.roles = SUBMITS_LISTS;
            role.seen = 1;
            role.states[Bucket::Ready as usize] = 1;
            role.labels[Activity::ExecuteLists as usize] = 1;
        }
    }
    let groups = groups();
    let naming = Naming { thread: &naming_thread, place: &naming_place, groups: &groups };
    let off = Switches { ip: false, ..switches_of(&[]) };
    let lines = report_lines(&stall, 6_000_000, 0, &off, &naming);
    assert_eq!(lines.len(), 8);
    assert!(lines.iter().all(|l| l.starts_with("stall: ")));
    assert!(lines[0].contains("(every 200 ms after 5 s)"), "{}", lines[0]);
    assert!(lines[0].ends_with("; no code places (VICTORY_STALL_IP=0); 1 or more threads with a role not shown"), "{}", lines[0]);
    assert!(lines.iter().all(|l| !l.contains("; code ") && !l.contains("called from")));
    assert_eq!(lines[6], "stall: thread 52 (submits lists): ready 100%; labels ExecuteLists 100%");
    // Code read for none of the samples.
    let s = switches_of(&[]);
    let mut one = Box::new(Stall::EMPTY);
    let role = one.role(5).unwrap();
    role.roles = PRESENTS;
    role.seen = 2;
    role.states[Bucket::Running as usize] = 2;
    role.labels[0] = 2;
    role.ip_failed = 2;
    let lines = report_lines(&one, 300_000, 0, &s, &naming);
    assert_eq!(lines.len(), 4);
    assert!(lines[1].ends_with(" no samples"), "{}", lines[1]);
    assert_eq!(lines[2], "stall: thread 5 (presents): running 100%; labels no label 100%; code not read (2 reads failed)");
    assert!(lines[3].contains("the submitting thread was between submissions, our line held 0; longest seen: nothing over 1 ms"));
}

#[test]
fn the_line_a_second_reads_as_the_log_reader_expects() {
    let second = Second {
        hard_faults: 1234,
        page_faults: 56_000,
        cpu: [9_000_000, 4_200_000, 300_000, 100_000, 100_000, 100_000],
        ready: 3,
        ready_title: 1,
        video: Video::Read([14 << 30, 9 << 30, 16 << 30, 1 << 29]),
        storage: StorageWindow {
            completed: 120,
            bytes: 85 << 20,
            queue_wait_us: [200, 3100, 5000],
            latency_us: [1000, 9000, 12_000],
            lane_full_waits: 2,
            lane_full_wait_us: 1500,
        },
        depth: (3, 2),
        log: LogStats { lines: 53, bytes: 18 * 1024, dropped: 0, longest_write_us: 300, queue_peak: 60, ..LogStats::default() },
        meter: (1200, 900),
        stalls: [1, 1, 0],
        unreported: 1,
        watchdog_us: 800,
        ip: true,
        suspensions: Suspensions { count: 150, total_ns: 4_620_000, longest_ns: 95_000, ..Suspensions::NONE },
        ..Second::default()
    };
    let line = second_line(&second);
    assert_eq!(
        line,
        "this second: 1234 hard faults, 56000 page faults; CPU ms the title 900, ours 420, driver and system 60; 3 \
         threads ready but not running (1 of the title); card memory 9.0 of 14.0 GiB, shared 0.5 of 16.0 GiB; \
         DirectStorage 120 done, 85.0 MiB, queue wait p50/p99/max 0.2/3.1/5.0 ms, latency 1.0/9.0/12.0 ms, 3 waiting, \
         2 running, 2 waits for room (1.5 ms); log 53 lines, 18.0 KiB, 0 dropped, longest write 0.3 ms, queue peak \
         60; the frame meter 1.2 ms (longest 0.9); stalls ended 2: 1 under 250 ms, 1 under 1 s, 0 of 1 s or more, 1 \
         not reported; threads suspended 150 times, 4.6 ms in all (longest 95 us, average 30 us); the watchdog 0.8 ms"
    );
    // What scripts/stall_report.py keys on: "N hard faults" in a line of
    // victory_hle::stall that is not a report, not a pool start, not the
    // frame meter's line, not a dropped-lines line.
    for word in ["stall:", "threads started:", "VICTORY_CORE_PLAN", "core plan", "memory inventory", "the frame meter took"] {
        assert!(!line.contains(word), "{word}");
    }
    assert!(!line.starts_with("log:"));
    let stalled = second_line(&Second { video: Video::InStall, lost: 2, ..Second::default() });
    assert!(stalled.contains("; card memory not read in a stall;"), "{stalled}");
    assert!(stalled.ends_with("the watchdog 0.0 ms (2 snapshots lost)"), "{stalled}");
    assert!(second_line(&Second::default()).contains("; card memory not known yet;"));
    // Half a stall without a present: not read either. A watchdog held up
    // says for how long.
    let late = second_line(&Second { video: Video::Late, held_up_us: 350_400, ..Second::default() });
    assert!(late.contains("; card memory not read (no title present for half of VICTORY_STALL_MS);"), "{late}");
    assert!(late.ends_with("the watchdog 0.0 ms; the watchdog held up 350 ms"), "{late}");
    assert!(!line.contains("held up"));
    for word in ["stall:", "threads started:", "VICTORY_CORE_PLAN", "core plan", "the frame meter took"] {
        assert!(!late.contains(word), "{word}");
    }
}

// --- live: this process ------------------------------------------------------------------

/// [`read_thread`] in the form the 0.10.6.2 tests below were written for:
/// the instruction pointer and the words of stack read; `None` if the thread
/// was not tried, could not be suspended or its context not read.
fn sample_thread(tid: u32, created: u64, stack: &mut [u64; STACK_WORDS]) -> Option<(u64, usize)> {
    read_thread(tid, created, stack).and_then(|one| one.ip())
}

/// The threads of this process in a snapshot taken now.
fn own_rows(snapshot: &mut Snapshot) -> Vec<ThreadRow> {
    // SAFETY: plain query.
    let pid = u64::from(unsafe { GetCurrentProcessId() });
    let buf = snapshot.take(true).expect("a snapshot");
    find_process(buf, pid).expect("this process in it").threads().collect()
}

/// Snapshots until thread `tid` is seen in `want` (a few hundred ms at most).
fn seen_in(tid: u32, want: Bucket) -> ThreadRow {
    let mut snapshot = Snapshot::new();
    let mut last = None;
    for _ in 0..200 {
        if let Some(row) = own_rows(&mut snapshot).into_iter().find(|r| r.tid == tid) {
            if bucket(row.state, row.wait_reason) == want {
                return row;
            }
            last = Some(row);
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    panic!("thread {tid} was never seen {want:?}; last {last:?}");
}

fn this_thread() -> u32 {
    // SAFETY: plain query.
    unsafe { GetCurrentThreadId() }
}

#[test]
fn a_snapshot_of_this_process_finds_this_thread_running() {
    let mut snapshot = Snapshot::new();
    let me = this_thread();
    let rows = own_rows(&mut snapshot);
    let mine = rows.iter().find(|r| r.tid == me).expect("this thread in the snapshot");
    assert_eq!(mine.state, RUNNING);
    assert!(mine.created > 0);
    assert!(rows.len() >= 2, "{rows:?}");
    // A snapshot the buffer is too small for is lost without growing it,
    // and taken once it may grow.
    let mut small = Snapshot { buf: vec![0; 64], used: 0, wanted: 0 };
    assert!(small.take(false).is_none());
    assert!(small.wanted > 512);
    assert_eq!(small.buf.len(), 64);
    assert!(small.take(true).is_some());
    assert!(small.buf.len() * 8 >= small.used);
}

#[test]
fn a_thread_in_sleep_is_sleeping() {
    use windows_sys::Win32::System::Threading::Sleep;
    let stop = Arc::new(AtomicBool::new(false));
    let (told, tid) = channel();
    let helper = {
        let stop = stop.clone();
        std::thread::spawn(move || {
            told.send(this_thread()).unwrap();
            while !stop.load(Relaxed) {
                // SAFETY: plain wait.
                unsafe { Sleep(20) };
            }
        })
    };
    let tid = tid.recv().unwrap();
    let row = seen_in(tid, Bucket::Sleeping);
    assert!(matches!(row.wait_reason, reason::DELAY_EXECUTION | reason::WR_DELAY_EXECUTION), "{row:?}");
    stop.store(true, Relaxed);
    helper.join().unwrap();
}

#[test]
fn a_thread_on_a_mutex_or_a_condition_variable_waits_on_a_lock() {
    // A condition variable.
    let pair = Arc::new((Mutex::new(false), Condvar::new()));
    let (told, tid) = channel();
    let helper = {
        let pair = pair.clone();
        std::thread::spawn(move || {
            told.send(this_thread()).unwrap();
            let (lock, woken) = &*pair;
            let mut done = lock.lock().unwrap();
            while !*done {
                done = woken.wait(done).unwrap();
            }
        })
    };
    let row = seen_in(tid.recv().unwrap(), Bucket::Locks);
    assert_eq!(row.state, WAITING);
    *pair.0.lock().unwrap() = true;
    pair.1.notify_all();
    helper.join().unwrap();
    // A mutex held by this thread.
    let lock = Arc::new(Mutex::new(0u32));
    let held = lock.lock().unwrap();
    let (told, tid) = channel();
    let helper = {
        let lock = lock.clone();
        std::thread::spawn(move || {
            told.send(this_thread()).unwrap();
            *lock.lock().unwrap() += 1;
        })
    };
    let row = seen_in(tid.recv().unwrap(), Bucket::Locks);
    assert_eq!(row.state, WAITING);
    drop(held);
    helper.join().unwrap();
    assert_eq!(*lock.lock().unwrap(), 1);
}

#[test]
fn a_spinning_thread_is_read_inside_this_exe_and_runs_on() {
    let stop = Arc::new(AtomicBool::new(false));
    let spins = Arc::new(AtomicU64::new(0));
    let (told, tid) = channel();
    let helper = {
        let (stop, spins) = (stop.clone(), spins.clone());
        std::thread::spawn(move || {
            told.send(this_thread()).unwrap();
            while !stop.load(Relaxed) {
                spins.fetch_add(1, Relaxed);
                std::hint::spin_loop();
            }
        })
    };
    let tid = tid.recv().unwrap();
    let modules = Modules::new();
    let exe = modules.find(modules.exe).expect("our exe is known");
    assert_eq!(exe.kind, ModuleKind::Exe);
    assert!(exe.end > exe.base + 0x1000, "its size is read");
    let mut stack = [0u64; STACK_WORDS];
    let mut inside = None;
    for _ in 0..50 {
        let (rip, words) = sample_thread(tid, 0, &mut stack).expect("the thread is read");
        assert!(words > 0, "its stack is copied");
        if (exe.base..exe.end).contains(&(rip as usize)) {
            inside = Some(rip);
            break;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    let rip = inside.expect("the instruction pointer in this exe");
    assert!(modules.place(rip).contains(&exe.name), "{}", modules.place(rip));
    let start = function_start(rip);
    assert!(start <= rip && rip - start < 1 << 20, "{start:#x} {rip:#x}");
    // Resumed: it counts on.
    let before = spins.load(Relaxed);
    let deadline = Instant::now() + Duration::from_secs(5);
    while spins.load(Relaxed) < before + 1000 {
        assert!(Instant::now() < deadline, "the thread runs on after it was read");
        std::thread::yield_now();
    }
    // Never this thread, nor a thread created at another time than asked.
    assert!(sample_thread(this_thread(), 0, &mut stack).is_none());
    assert!(sample_thread(tid, 1, &mut stack).is_none());
    // The creation time the snapshot gives is the one that lets it be read.
    let row = own_rows(&mut Snapshot::new()).into_iter().find(|r| r.tid == tid).expect("the thread in a snapshot");
    assert!(sample_thread(tid, row.created, &mut stack).is_some());
    stop.store(true, Relaxed);
    helper.join().unwrap();
    // Resumed and ended: nothing left suspended.
    assert!(stop.load(Relaxed));
}

#[test]
fn threads_and_modules_of_this_process_are_named() {
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    let (told, tid) = channel();
    let (go, wait) = channel::<()>();
    let named = std::thread::Builder::new()
        .name("victory-test-7".into())
        .spawn(move || {
            told.send(this_thread()).unwrap();
            let _ = wait.recv();
        })
        .unwrap();
    let named_tid = tid.recv().unwrap();
    let (told, tid) = channel();
    let (go_too, wait) = channel::<()>();
    let unnamed = std::thread::spawn(move || {
        told.send(this_thread()).unwrap();
        let _ = wait.recv();
    });
    let unnamed_tid = tid.recv().unwrap();
    let mut modules = Modules::new();
    modules.refresh();
    let c = classify_thread(named_tid, 0, &mut modules);
    assert_eq!((c.class, c.named, c.group.as_str()), (Class::Ours, true, "victory-test"));
    let c = classify_thread(unnamed_tid, 0, &mut modules);
    assert_eq!((c.class, c.named, c.group.as_str()), (Class::Ours, false, "unnamed"), "a Rust thread starts in our exe");
    // The watchdog's own thread is ours whatever it is.
    let c = classify_thread(unnamed_tid, unnamed_tid, &mut modules);
    assert_eq!((c.class, c.named), (Class::Ours, true));
    go.send(()).unwrap();
    go_too.send(()).unwrap();
    named.join().unwrap();
    unnamed.join().unwrap();
    // Modules: ntdll by its kind and name.
    let wide: Vec<u16> = "ntdll.dll\0".encode_utf16().collect();
    // SAFETY: a NUL-terminated name; no reference taken.
    let ntdll = unsafe { GetModuleHandleW(wide.as_ptr()) } as usize;
    assert_eq!(modules.kind_at(ntdll + 0x1000), Some(ModuleKind::Ntdll));
    assert_eq!(modules.place(ntdll as u64 + 0x1234).to_ascii_lowercase(), "ntdll.dll+0x1234");
    let mut fresh = Modules::new();
    assert_eq!(fresh.kind_at(ntdll + 16), None);
    assert_eq!(fresh.learn(ntdll + 16), Some(ModuleKind::Ntdll));
    assert_eq!(fresh.learn(1), None);
}

#[test]
fn the_watchdog_runs_through_a_stall_in_this_process() {
    // No title here: no roles, nothing presents. The pieces still run: the
    // line a second, a stall's samples and its report.
    let s = switches_of(&[]);
    let mut watch = Watch::new(s);
    assert!(!watch.threads.list.is_empty(), "this process's threads are classified");
    assert!(watch.threads.list.iter().any(|k| k.class == Class::Ours));
    let now = victory_gpu::now_us();
    watch.second(now);
    watch.begin(now.saturating_sub(300_000) + 1, now);
    for _ in 0..3 {
        watch.observe(victory_gpu::now_us(), SAMPLE);
    }
    assert_eq!(watch.stall.samples + watch.stall.lost, 4);
    let ours = &watch.stall.classes[Class::Ours as usize];
    assert!(ours.threads > 0 && ours.states.iter().sum::<u32>() > 0);
    // A thread started in the stall is new: counted as such, in no class
    // ("other" holds no more threads than it had known ones; a role moves a
    // thread to the title's, never to "other").
    let other = watch.threads.list.iter().filter(|k| k.class == Class::Other).count() as u32;
    let (told, tid) = channel();
    let (go, wait) = channel::<()>();
    let late = std::thread::spawn(move || {
        told.send(this_thread()).unwrap();
        let _ = wait.recv();
    });
    let late_tid = tid.recv().unwrap();
    watch.observe(victory_gpu::now_us(), SAMPLE);
    assert!(watch.stall.unknown >= 1 || watch.stall.lost > 0);
    assert!(!watch.threads.list.iter().any(|k| k.tid == late_tid), "not classified in a stall");
    assert!(watch.stall.classes[Class::Other as usize].threads <= other);
    watch.second(victory_gpu::now_us());
    watch.end(victory_gpu::now_us(), 400_000);
    assert!(!watch.in_stall);
    assert_eq!(watch.window.stalls, [0, 1, 0]);
    // After the stall it is classified.
    assert!(watch.threads.list.iter().any(|k| k.tid == late_tid && k.class == Class::Ours));
    go.send(()).unwrap();
    late.join().unwrap();
    let lines = watch.report(400_000);
    assert_eq!(lines.len(), 3, "{lines:#?}");
    assert!(lines[0].starts_with("stall: 400 ms without a title present, 5 samples every 20 ms"), "{}", lines[0]);
    assert!(lines[1].contains(" ours ("), "{}", lines[1]);
}

// --- suspensions: the resume guarantee, the calls made, the timing (0.10.6.2.1) ---------------

/// A call a suspension made, as the double saw it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Call {
    Clock,
    Suspend,
    Context,
    /// `ReadProcessMemory` of this many bytes.
    Read(usize),
    Resume,
}

/// The step a [`Double`] fails at.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Fail {
    Nothing,
    Suspend,
    Context,
    /// The read of the whole 64 words; the second, to the page's end, works.
    WholeStack,
    /// Both reads of the stack.
    Stack,
    Resume,
    /// `GetThreadContext` panics (a bug of ours while the thread is suspended).
    PanicInContext,
}

/// The double's stack pointer: 0xf40 into its page, 192 bytes before its end.
const RSP: u64 = 0x7ff0_0000_1f40;
const RIP: u64 = 0x1_4000_1234;

/// A thread that is not one. Every call is recorded in order, into a fixed
/// array: its calls allocate nothing either (only [`Double::calls`], which
/// the tests use after the suspension, makes a `Vec`). Its clock moves on by
/// what each call costs (suspend 2 us, context 20 us, a read 5 us, resume
/// 3 us); the step asked for fails.
struct Double {
    fail: Fail,
    calls: [Option<Call>; 12],
    made: usize,
    now_ns: u64,
}

impl Double {
    fn new(fail: Fail) -> Double {
        Double { fail, calls: [None; 12], made: 0, now_ns: 1_000_000 }
    }

    fn record(&mut self, call: Call, cost_ns: u64) {
        self.calls[self.made] = Some(call);
        self.made += 1;
        self.now_ns += cost_ns;
    }

    /// The calls made so far, in order (for the tests, after the suspension).
    fn calls(&self) -> Vec<Call> {
        self.calls[..self.made].iter().flatten().copied().collect()
    }
}

impl Region for Double {
    fn context(&mut self) -> Option<(u64, u64)> {
        self.record(Call::Context, 20_000);
        assert!(self.fail != Fail::PanicInContext, "a fault while the thread is suspended");
        (self.fail != Fail::Context).then_some((RIP, RSP))
    }

    fn read(&mut self, at: u64, into: &mut [u64; STACK_WORDS], len: usize) -> (bool, usize) {
        assert_eq!(at, RSP);
        // Looked up in the fixed array: no `Vec` while the thread is suspended.
        let first = !self.calls[..self.made].iter().flatten().any(|c| matches!(c, Call::Read(_)));
        self.record(Call::Read(len), 5_000);
        if self.fail == Fail::Stack || (self.fail == Fail::WholeStack && first) {
            return (false, 0);
        }
        let len = len.min(size_of_val(into));
        for (i, word) in into[..len / 8].iter_mut().enumerate() {
            *word = 0xab00 + i as u64;
        }
        (true, len)
    }
}

impl Suspendable for Double {
    fn suspend(&mut self) -> bool {
        self.record(Call::Suspend, 2_000);
        self.fail != Fail::Suspend
    }

    fn resume(&mut self) -> bool {
        self.record(Call::Resume, 3_000);
        self.fail != Fail::Resume
    }

    fn clock(&mut self) -> u64 {
        self.record(Call::Clock, 0);
        self.now_ns
    }
}

const EVERY_FAILURE: [Fail; 6] = [Fail::Nothing, Fail::Suspend, Fail::Context, Fail::WholeStack, Fail::Stack, Fail::Resume];

/// A successful SuspendThread is followed by exactly one ResumeThread on
/// every path, a failed one by none; each failure is counted at its step,
/// and only a failed ResumeThread puts suspends and resumes out of balance.
#[test]
fn a_suspended_thread_is_resumed_exactly_once_whatever_fails() {
    use Call::*;
    let whole = size_of::<[u64; STACK_WORDS]>();
    let to_page_end = 4096 - (RSP as usize & 4095);
    assert_eq!((whole, to_page_end), (512, 192));
    let mut seen = Suspensions::default();
    let mut balance = Balance::default();
    for fail in EVERY_FAILURE {
        let mut double = Double::new(fail);
        let mut stack = [0u64; STACK_WORDS];
        let one = suspend_and_read(&mut double, &mut stack);
        let calls = double.calls();
        let want: &[Call] = match fail {
            Fail::Suspend => &[Clock, Suspend],
            Fail::Context => &[Clock, Suspend, Context, Resume, Clock],
            Fail::WholeStack | Fail::Stack => &[Clock, Suspend, Context, Read(whole), Read(to_page_end), Resume, Clock],
            _ => &[Clock, Suspend, Context, Read(whole), Resume, Clock],
        };
        assert_eq!(calls, want, "{fail:?}");
        let resumes = calls.iter().filter(|&&c| c == Resume).count();
        assert_eq!(resumes, usize::from(one.suspended), "{fail:?}: one ResumeThread per successful SuspendThread");
        assert_eq!(one.suspended, fail != Fail::Suspend, "{fail:?}");
        let expected = match fail {
            Fail::Nothing => Suspension {
                suspended: true,
                rip: Some(RIP),
                bytes: 512,
                stack_failed: false,
                resumed: true,
                took_ns: 30_000,
            },
            Fail::Suspend => Suspension::default(),
            Fail::Context => {
                Suspension { suspended: true, rip: None, bytes: 0, stack_failed: false, resumed: true, took_ns: 25_000 }
            }
            Fail::WholeStack => Suspension {
                suspended: true,
                rip: Some(RIP),
                bytes: 192,
                stack_failed: false,
                resumed: true,
                took_ns: 35_000,
            },
            Fail::Stack => {
                Suspension { suspended: true, rip: Some(RIP), bytes: 0, stack_failed: true, resumed: true, took_ns: 35_000 }
            }
            _ => Suspension {
                suspended: true,
                rip: Some(RIP),
                bytes: 512,
                stack_failed: false,
                resumed: false,
                took_ns: 30_000,
            },
        };
        assert_eq!(one, expected, "{fail:?}");
        seen.note(&one);
        balance.note(&one);
    }
    // What the report of a stall and the line a second add up.
    assert_eq!(
        seen,
        Suspensions {
            count: 5,
            total_ns: 30_000 + 25_000 + 35_000 + 35_000 + 30_000,
            longest_ns: 35_000,
            failed_suspend: 1,
            failed_context: 1,
            failed_stack: 1,
            failed_resume: 1,
        }
    );
    assert_eq!((seen.average_ns(), seen.failures()), (31_000, 4));
    assert_eq!((balance.suspended, balance.resumed), (5, 4), "only the failed ResumeThread is missing");
    // What the samples keep: the pointer and the words read, if the context was read.
    assert_eq!(
        Suspension { rip: Some(RIP), bytes: 192, ..Suspension::default() }.ip(),
        Some((RIP, 24))
    );
    assert_eq!(Suspension { rip: Some(RIP), stack_failed: true, ..Suspension::default() }.ip(), Some((RIP, 0)));
    assert_eq!(Suspension { suspended: true, ..Suspension::default() }.ip(), None);
}

/// No allocator can count what this test binary allocates while a thread is
/// suspended: victory-gpu, a dependency, installs the process's
/// `#[global_allocator]` (its heap, or copystat's counting allocator with
/// `diagnostics`), and a second one would not link. So the double stands in
/// for the thread and records every call, in order: between SuspendThread
/// and ResumeThread there is nothing but GetThreadContext and
/// ReadProcessMemory into the stack buffer made before, and the clock is
/// read only immediately before SuspendThread and after ResumeThread.
#[test]
fn while_a_thread_is_suspended_only_its_context_and_stack_are_read() {
    for fail in EVERY_FAILURE {
        let mut double = Double::new(fail);
        let mut stack = [0u64; STACK_WORDS];
        suspend_and_read(&mut double, &mut stack);
        let calls = double.calls();
        let Some(from) = calls.iter().position(|&c| c == Call::Suspend) else { panic!("{fail:?}: {calls:?}") };
        assert_eq!(calls[..from], [Call::Clock], "{fail:?}: the clock immediately before SuspendThread");
        let Some(to) = calls.iter().position(|&c| c == Call::Resume) else {
            assert_eq!(fail, Fail::Suspend, "{calls:?}");
            assert_eq!(calls.len(), from + 1, "{fail:?}: nothing after a failed SuspendThread");
            continue;
        };
        for call in &calls[from + 1..to] {
            assert!(matches!(call, Call::Context | Call::Read(_)), "{fail:?}: {call:?} while suspended in {calls:?}");
        }
        assert!(
            calls[from + 1..to].iter().all(|c| !matches!(c, Call::Read(n) if *n > size_of_val(&stack))),
            "{fail:?}: reads stay in the buffer"
        );
        assert_eq!(calls[to + 1..], [Call::Clock], "{fail:?}: the clock immediately after ResumeThread");
    }
}

/// A region that returns early while the thread is suspended, as `?` does.
/// (Through the guard only the thread's context and stack can be reached.)
fn give_up_early<S: Suspendable>(calls: &mut S) -> Option<u64> {
    let mut held = Suspended::begin(calls)?;
    let (rip, _) = held.context()?;
    Some(rip)
}

#[test]
fn the_guard_resumes_once_when_ended_dropped_returned_from_or_unwound() {
    use Call::*;
    // Ended, then dropped: one ResumeThread.
    let mut double = Double::new(Fail::Nothing);
    let held = Suspended::begin(&mut double).expect("suspended");
    assert!(held.end());
    assert_eq!(double.calls(), [Suspend, Resume]);
    // Dropped without being ended.
    let mut double = Double::new(Fail::Nothing);
    drop(Suspended::begin(&mut double).expect("suspended"));
    assert_eq!(double.calls(), [Suspend, Resume]);
    // An early return while suspended.
    let mut double = Double::new(Fail::Context);
    assert_eq!(give_up_early(&mut double), None);
    assert_eq!(double.calls(), [Suspend, Context, Resume]);
    let mut double = Double::new(Fail::Nothing);
    assert_eq!(give_up_early(&mut double), Some(RIP));
    assert_eq!(double.calls(), [Suspend, Context, Resume]);
    // A failed SuspendThread: nothing to resume.
    let mut double = Double::new(Fail::Suspend);
    assert!(Suspended::begin(&mut double).is_none());
    assert_eq!(double.calls(), [Suspend]);
    // A panic while suspended: resumed as it unwinds.
    let mut double = Double::new(Fail::PanicInContext);
    let mut stack = [0u64; STACK_WORDS];
    let caught =
        std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| suspend_and_read(&mut double, &mut stack)));
    assert!(caught.is_err());
    assert_eq!(double.calls(), [Clock, Suspend, Context, Resume]);
}

#[test]
fn a_failed_resume_is_warned_of_once_for_each_difference_at_most_once_a_minute() {
    const S: u64 = 1_000_000;
    let ok = Suspension { suspended: true, resumed: true, ..Suspension::default() };
    let not_resumed = Suspension { suspended: true, resumed: false, ..Suspension::default() };
    let not_suspended = Suspension::default();
    let mut balance = Balance::default();
    balance.note(&ok);
    balance.note(&not_suspended);
    assert_eq!(balance.warning(10 * S), None, "in balance");
    balance.note(&not_resumed);
    assert_eq!(
        balance.warning(11 * S).as_deref(),
        Some(
            "the stall watchdog suspended threads 2 times and resumed them 1 times: a ResumeThread failed, and a \
             thread may still be suspended (VICTORY_STALL_IP=0: none suspended)"
        )
    );
    assert_eq!(balance.warning(12 * S), None, "once for this difference");
    balance.note(&ok);
    assert_eq!(balance.warning(13 * S), None, "the same difference");
    balance.note(&not_resumed);
    assert_eq!(balance.warning(70 * S), None, "a new difference, within the minute");
    let later = balance.warning(71 * S + 1).expect("a minute after the last");
    assert!(later.contains("suspended threads 4 times and resumed them 2 times"), "{later}");
    assert_eq!((balance.suspended, balance.resumed), (4, 2), "the counting goes on");
    // Words the log reader takes for other lines are not among these.
    for word in ["stall:", "threads started:", "hard fault", "VICTORY_CORE_PLAN", "core plan", "the frame meter took"] {
        assert!(!later.contains(word), "{word}");
    }
}

#[test]
fn the_line_a_second_says_how_long_threads_were_suspended() {
    let suspensions = Suspensions {
        count: 40,
        total_ns: 2_345_678,
        longest_ns: 151_999,
        failed_suspend: 1,
        failed_context: 0,
        failed_stack: 2,
        failed_resume: 0,
    };
    let on = second_line(&Second { ip: true, suspensions, watchdog_us: 3200, ..Second::default() });
    assert!(
        on.ends_with(
            "0 not reported; threads suspended 40 times, 2.3 ms in all (longest 151 us, average 58 us), failed at \
             SuspendThread 1, GetThreadContext 0, ReadProcessMemory 2, ResumeThread 0; the watchdog 3.2 ms"
        ),
        "{on}"
    );
    // Sampling on and nothing suspended: zeros, no failures.
    let zeros = second_line(&Second { ip: true, ..Second::default() });
    assert!(
        zeros.ends_with(
            "0 not reported; threads suspended 0 times, 0.0 ms in all (longest 0 us, average 0 us); the watchdog 0.0 ms"
        ),
        "{zeros}"
    );
    // Off: no thread is ever suspended.
    let off = second_line(&Second { ip: false, suspensions, ..Second::default() });
    assert!(off.ends_with("0 not reported; no thread suspended (VICTORY_STALL_IP=0); the watchdog 0.0 ms"), "{off}");
    assert!(!off.contains("threads suspended"));
    // A watchdog held up, snapshots lost: as before, after the suspensions.
    let held = second_line(&Second { ip: true, lost: 2, held_up_us: 350_400, ..Second::default() });
    assert!(held.ends_with("(longest 0 us, average 0 us); the watchdog 0.0 ms (2 snapshots lost); the watchdog held up 350 ms"));
    for line in [&on, &zeros, &off, &held] {
        assert!(line.starts_with("this second: 0 hard faults, 0 page faults; "), "{line}");
        for word in ["stall:", "threads started:", "VICTORY_CORE_PLAN", "core plan", "memory inventory", "the frame meter took"] {
            assert!(!line.contains(word), "{word}");
        }
    }
}

#[test]
fn a_reports_first_line_says_how_long_threads_were_suspended_in_the_stall() {
    let mut stall = synthetic();
    stall.suspensions.failed_context = 3;
    stall.suspensions.failed_resume = 1;
    let s = switches_of(&[]);
    let groups = groups();
    let naming = Naming { thread: &naming_thread, place: &naming_place, groups: &groups };
    let lines = report_lines(&stall, 3_134_400, 0, &s, &naming);
    assert!(
        lines[0].ends_with(
            "(VICTORY_STALL_REPORTS=20 a minute under 1 s); threads suspended 100 times, 3.4 ms in all (longest 120 us, \
             average 34 us), failed at SuspendThread 0, GetThreadContext 3, ReadProcessMemory 0, ResumeThread 1"
        ),
        "{}",
        lines[0]
    );
    // Lost samples come after it, as before.
    stall.lost = 2;
    let lines = report_lines(&stall, 3_134_400, 0, &s, &naming);
    assert!(lines[0].ends_with("ResumeThread 1; 2 samples lost (the snapshot buffer was too small)"), "{}", lines[0]);
    // Off: no thread was suspended, and the line says no code places instead.
    let off = Switches { ip: false, ..s };
    let lines = report_lines(&stall, 3_134_400, 0, &off, &naming);
    assert!(!lines[0].contains("suspended"), "{}", lines[0]);
    assert!(lines[0].ends_with("; no code places (VICTORY_STALL_IP=0)"), "{}", lines[0]);
    // A stall starts with none.
    let mut fresh = Box::new(Stall::EMPTY);
    fresh.suspensions.count = 9;
    fresh.begin(1, 2, HostContext::default());
    assert_eq!(fresh.suspensions, Suspensions::default());
}

/// The real thread calls, on a thread of this process that spins: each
/// suspension is timed, the thread is resumed every time and runs on. The
/// real clock counts nanoseconds: each suspension takes no longer than the
/// whole call around it, timed outside it (a clock running fast would say
/// more), and at least a microsecond (SuspendThread, GetThreadContext,
/// ReadProcessMemory and ResumeThread on another thread take well over
/// that; a clock in microseconds would say a few dozen "ns").
#[test]
fn a_real_suspension_is_timed_and_the_thread_runs_on() {
    let stop = Arc::new(AtomicBool::new(false));
    let spins = Arc::new(AtomicU64::new(0));
    let (told, tid) = channel();
    let helper = {
        let (stop, spins) = (stop.clone(), spins.clone());
        std::thread::spawn(move || {
            told.send(this_thread()).unwrap();
            while !stop.load(Relaxed) {
                spins.fetch_add(1, Relaxed);
                std::hint::spin_loop();
            }
        })
    };
    let tid = tid.recv().unwrap();
    let mut seen = Suspensions::default();
    let mut balance = Balance::default();
    let mut stack = [0u64; STACK_WORDS];
    for _ in 0..20 {
        let outer = Instant::now();
        let one = read_thread(tid, 0, &mut stack).expect("the thread is tried");
        let around_ns = outer.elapsed().as_nanos() as u64;
        if one.suspended {
            assert!(one.took_ns <= around_ns, "{} ns suspended within a call of {around_ns} ns: {one:?}", one.took_ns);
            assert!(one.took_ns >= 1_000, "a suspension of {} ns: the clock is not in ns? {one:?}", one.took_ns);
        }
        seen.note(&one);
        balance.note(&one);
        std::thread::sleep(Duration::from_millis(1));
    }
    assert_eq!((seen.count, seen.failed_suspend), (20, 0), "every SuspendThread succeeded: {seen:?}");
    assert!(seen.total_ns > 0, "{seen:?}");
    assert!(seen.longest_ns >= seen.average_ns() && seen.longest_ns <= seen.total_ns, "{seen:?}");
    assert!(seen.longest_ns < 1_000_000_000, "suspended for a moment, not a second: {seen:?}");
    assert_eq!((seen.failed_context, seen.failed_resume), (0, 0), "{seen:?}");
    assert_eq!(balance.suspended, u64::from(seen.count));
    assert_eq!(balance.resumed, balance.suspended, "every suspension resumed");
    assert_eq!(balance.warning(victory_gpu::now_us()), None);
    let clause = suspensions_clause(&seen);
    assert!(clause.starts_with(&format!("threads suspended {} times, ", seen.count)), "{clause}");
    // Resumed: it counts on.
    let before = spins.load(Relaxed);
    let deadline = Instant::now() + Duration::from_secs(5);
    while spins.load(Relaxed) < before + 1000 {
        assert!(Instant::now() < deadline, "the thread runs on after it was suspended");
        std::thread::yield_now();
    }
    stop.store(true, Relaxed);
    helper.join().unwrap();
}

/// The watchdog's window carries the second's suspensions to the line a
/// second, with the switch, and starts again.
#[test]
fn the_line_a_second_takes_the_windows_suspensions() {
    let s = switches_of(&[]);
    let mut watch = Watch::new(s);
    let one = Suspension { suspended: true, rip: Some(1), bytes: 512, resumed: true, took_ns: 42_000, ..Suspension::default() };
    watch.window.suspensions.note(&one);
    watch.window.suspensions.note(&Suspension::default());
    let second = watch.take_second(victory_gpu::now_us());
    assert!(second.ip);
    assert_eq!(
        second.suspensions,
        Suspensions { count: 1, total_ns: 42_000, longest_ns: 42_000, failed_suspend: 1, ..Suspensions::NONE }
    );
    let line = second_line(&second);
    assert!(
        line.contains(
            "; threads suspended 1 times, 0.0 ms in all (longest 42 us, average 42 us), failed at SuspendThread 1, \
             GetThreadContext 0, ReadProcessMemory 0, ResumeThread 0; the watchdog "
        ),
        "{line}"
    );
    assert_eq!(watch.window.suspensions, Suspensions::default(), "the next second starts again");
    let off = switches_of(&[("VICTORY_STALL_IP", "0")]);
    let mut watch = Watch::new(off);
    let second = watch.take_second(victory_gpu::now_us());
    assert!(second_line(&second).contains("; no thread suspended (VICTORY_STALL_IP=0); the watchdog "));
}

/// What the watchdog does with each suspension it tried ([`tally`], called
/// from [`suspend_roles`] after the thread was resumed): the same result goes to the
/// second's tally, the stall's and the balance; each failure is counted at
/// its step; only the failed ResumeThread makes the balance warn.
#[test]
fn one_suspension_is_tallied_for_the_second_the_stall_and_the_balance() {
    const S: u64 = 1_000_000;
    let mut window = Window::default();
    let mut stall = Box::new(Stall::EMPTY);
    let mut balance = Balance::default();
    for (i, fail) in EVERY_FAILURE.into_iter().enumerate() {
        let mut double = Double::new(fail);
        let mut stack = [0u64; STACK_WORDS];
        let one = suspend_and_read(&mut double, &mut stack);
        let before = window.suspensions;
        tally(&one, &mut window, &mut stall, &mut balance);
        let mut alone = before;
        alone.note(&one);
        assert_eq!(window.suspensions, alone, "{fail:?}: the second's tally takes this result");
        assert_eq!(stall.suspensions, window.suspensions, "{fail:?}: the stall's takes the same");
        let warned = balance.warning(10 * S + i as u64);
        if fail == Fail::Resume {
            let warned = warned.expect("a failed ResumeThread is warned of");
            assert!(warned.contains("suspended threads 5 times and resumed them 4 times"), "{warned}");
        } else {
            assert_eq!(warned, None, "{fail:?}: suspends and resumes in balance");
        }
    }
    let all = Suspensions {
        count: 5,
        total_ns: 30_000 + 25_000 + 35_000 + 35_000 + 30_000,
        longest_ns: 35_000,
        failed_suspend: 1,
        failed_context: 1,
        failed_stack: 1,
        failed_resume: 1,
    };
    assert_eq!((window.suspensions, stall.suspensions), (all, all));
    assert_eq!((balance.suspended, balance.resumed), (5, 4));
    // What the line a second and the report's first line then say.
    let clause = "threads suspended 5 times, 0.2 ms in all (longest 35 us, average 31 us), failed at SuspendThread 1, \
                  GetThreadContext 1, ReadProcessMemory 1, ResumeThread 1";
    assert_eq!(suspensions_clause(&window.suspensions), clause);
    assert!(second_line(&Second { ip: true, suspensions: window.suspensions, ..Second::default() }).contains(clause));
    // A thread not tried (not opened, or not the thread seen) is not tallied:
    // `read_thread` gives no result for it.
    let mut fresh = Window::default();
    let mut fresh_stall = Box::new(Stall::EMPTY);
    let mut fresh_balance = Balance::default();
    tally(&Suspension::default(), &mut fresh, &mut fresh_stall, &mut fresh_balance);
    assert_eq!(fresh.suspensions, Suspensions { failed_suspend: 1, ..Suspensions::NONE });
    assert_eq!((fresh_balance.suspended, fresh_balance.resumed), (0, 0), "a failed SuspendThread owes no resume");
    assert_eq!(fresh_balance.warning(S), None);
}

/// How the watchdog hands a sample's role threads to the suspension and the
/// tallies ([`suspend_roles`], from `observe`; the test process has no role
/// threads, so `observe` never suspends one here). Only threads that may be
/// suspended are tried, with their creation time. Every result `read` gives,
/// a failed SuspendThread among them, goes to the second's tally, the
/// stall's and the balance alike; a thread not tried (`None`) to none of
/// them. The role's tally counts the code read or a failed read, the
/// function the pointer was in and where a wait was called from, from the
/// words `read` put in the stack (only the words read). Only a failed
/// ResumeThread makes it return the warning.
#[test]
fn each_role_thread_of_a_sample_is_read_tallied_and_placed() {
    const S: u64 = 1_000_000;
    // Outside every module: a pointer there is its own place.
    const AT: u64 = 0x10;
    let modules = Modules::new();
    let exe = modules.find(modules.exe).expect("our exe is known");
    // A word in a function of this exe (one with unwind data).
    let code = (exe.base + 0x1000..exe.end)
        .step_by(16)
        .map(|at| at as u64)
        .find(|&at| function_entry(at).is_some())
        .expect("a function of this exe");
    let read_ok = Suspension { suspended: true, rip: Some(AT), bytes: 16, resumed: true, took_ns: 30_000, ..Suspension::default() };
    let not_resumed =
        Suspension { suspended: true, rip: Some(AT + 0x10), bytes: 0, stack_failed: true, resumed: false, took_ns: 40_000 };
    let mut tried = Vec::new();
    let mut read = |tid: u32, created: u64, stack: &mut [u64; STACK_WORDS]| {
        tried.push((tid, created));
        match tid {
            101 => {
                stack[0] = 8; // not code: passed over
                stack[1] = code;
                Some(read_ok)
            }
            102 => Some(Suspension::default()), // SuspendThread failed
            104 => None,                        // not tried: not opened, or not the thread seen
            105 => Some(not_resumed),
            _ => panic!("thread {tid} may not be suspended"),
        }
    };
    let mut window = Window::default();
    let mut stall = Box::new(Stall::EMPTY);
    let mut balance = Balance::default();
    let mut stack = [0u64; STACK_WORDS];
    // The sample found them first, as `observe` does.
    for tid in 101..=105 {
        assert!(stall.role(tid).is_some());
    }
    let sample = [(101, 7, true), (102, 0, true), (103, 0, false), (104, 0, true)];
    let warned = suspend_roles(&sample, &mut read, &mut window, &mut stall, &mut balance, &modules, &mut stack, 10 * S);
    assert_eq!(warned, None, "suspends and resumes in balance");
    let first = Suspensions { count: 1, total_ns: 30_000, longest_ns: 30_000, failed_suspend: 1, ..Suspensions::NONE };
    assert_eq!((window.suspensions, stall.suspensions), (first, first));
    assert_eq!((balance.suspended, balance.resumed), (1, 1));
    let warned = suspend_roles(&[(105, 0, true)], &mut read, &mut window, &mut stall, &mut balance, &modules, &mut stack, 11 * S);
    let warned = warned.expect("a failed ResumeThread is warned of");
    assert!(warned.contains("suspended threads 2 times and resumed them 1 times"), "{warned}");
    let warned = suspend_roles(&[(101, 7, true)], &mut read, &mut window, &mut stall, &mut balance, &modules, &mut stack, 12 * S);
    assert_eq!(warned, None, "the same difference");
    assert_eq!(tried, [(101, 7), (102, 0), (104, 0), (105, 0), (101, 7)], "only those that may be suspended");
    let all = Suspensions {
        count: 3,
        total_ns: 30_000 + 40_000 + 30_000,
        longest_ns: 40_000,
        failed_suspend: 1,
        failed_context: 0,
        failed_stack: 1,
        failed_resume: 1,
    };
    assert_eq!((window.suspensions, stall.suspensions), (all, all));
    assert_eq!((balance.suspended, balance.resumed), (3, 2));
    let role = |tid: u32| *stall.roles[..stall.role_count].iter().find(|r| r.tid == tid).expect("a role");
    let reads: Vec<(u32, u32)> = (101..=105).map(|tid| (role(tid).ip_read, role(tid).ip_failed)).collect();
    assert_eq!(reads, [(2, 0), (0, 1), (0, 0), (0, 1), (1, 0)], "code read, or not, per role thread");
    assert_eq!(role(101).places.top(4), [(AT, 2)]);
    assert_eq!(role(101).called.top(4), [([function_start(code), 0], 2)], "called from the word in this exe");
    assert_eq!(role(105).places.top(4), [(AT + 0x10, 1)]);
    assert!(role(105).called.top(4).is_empty(), "no word read, none looked at");
}

/// The line a second splits the log lines dropped by severity when any were
/// (0.10.6.2.1); with none it reads as in 0.10.6.2.
#[test]
fn the_line_a_second_splits_the_log_lines_dropped_by_severity() {
    let second = Second {
        hard_faults: 1234,
        page_faults: 56_000,
        cpu: [9_000_000, 4_200_000, 300_000, 100_000, 100_000, 100_000],
        ready: 3,
        ready_title: 1,
        video: Video::Read([14 << 30, 9 << 30, 16 << 30, 1 << 29]),
        storage: StorageWindow {
            completed: 120,
            bytes: 85 << 20,
            queue_wait_us: [200, 3100, 5000],
            latency_us: [1000, 9000, 12_000],
            lane_full_waits: 2,
            lane_full_wait_us: 1500,
        },
        depth: (3, 2),
        log: LogStats {
            lines: 53,
            bytes: 18 * 1024,
            dropped: 9,
            dropped_info: 6,
            dropped_warn: 2,
            dropped_error: 1,
            longest_write_us: 250_000,
            queue_peak: 16_384,
        },
        meter: (1200, 900),
        stalls: [1, 1, 0],
        unreported: 1,
        watchdog_us: 800,
        ip: true,
        suspensions: Suspensions { count: 150, total_ns: 4_620_000, longest_ns: 95_000, ..Suspensions::NONE },
        ..Second::default()
    };
    assert_eq!(
        second_line(&second),
        "this second: 1234 hard faults, 56000 page faults; CPU ms the title 900, ours 420, driver and system 60; 3 \
         threads ready but not running (1 of the title); card memory 9.0 of 14.0 GiB, shared 0.5 of 16.0 GiB; \
         DirectStorage 120 done, 85.0 MiB, queue wait p50/p99/max 0.2/3.1/5.0 ms, latency 1.0/9.0/12.0 ms, 3 waiting, \
         2 running, 2 waits for room (1.5 ms); log 53 lines, 18.0 KiB, 9 dropped (6 info or lower, 2 warnings, 1 \
         errors), longest write 250.0 ms, queue peak 16384; the frame meter 1.2 ms (longest 0.9); stalls ended 2: 1 \
         under 250 ms, 1 under 1 s, 0 of 1 s or more, 1 not reported; threads suspended 150 times, 4.6 ms in all \
         (longest 95 us, average 30 us); the watchdog 0.8 ms"
    );
    // Only warnings dropped: the other two say 0.
    let warnings = second_line(&Second {
        log: LogStats { dropped: 4, dropped_warn: 4, ..LogStats::default() },
        ..Second::default()
    });
    assert!(warnings.contains("; log 0 lines, 0.0 KiB, 4 dropped (0 info or lower, 4 warnings, 0 errors), longest write "), "{warnings}");
    // None dropped: "0 dropped", no split, as 0.10.6.2 wrote it.
    let none = second_line(&Second::default());
    assert!(none.contains("; log 0 lines, 0.0 KiB, 0 dropped, longest write 0.0 ms, queue peak 0; the frame meter "), "{none}");
    assert!(!none.contains("info or lower"));
    // Words the log reader takes for other lines are not among these.
    for line in [&warnings, &none] {
        assert!(!line.starts_with("log:"));
        for word in ["stall:", "threads started:", "VICTORY_CORE_PLAN", "core plan", "the frame meter took"] {
            assert!(!line.contains(word), "{word}");
        }
    }
}
