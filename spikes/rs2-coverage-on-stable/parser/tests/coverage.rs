//! RS2's probes, run inside an integration-test binary as a property would be. Each test writes
//! what it saw to `$FACTS_DIR/facts.tsv` as `scenario<TAB>fact<TAB>value`, and the ids to files
//! beside it, so `run.sh` can compare builds and runs. Built without the coverage passes, every
//! test records that there are no counters and stops: what a library would take as "fall back to
//! rounds".

use std::collections::BTreeSet;
use std::fmt::Write as _;
use std::io::Write as _;
use std::path::PathBuf;
use std::sync::Mutex;

use parser::{ADMIN_TOPIC, Message, SHUTDOWN, UNCHECKED, encode, parse};

/// The counters are the process's: tests that reset and read them take turns.
static COUNTERS: Mutex<()> = Mutex::new(());

fn facts_dir() -> Option<PathBuf> {
    std::env::var_os("FACTS_DIR").map(PathBuf::from)
}

fn scenario() -> String {
    std::env::var("FACTS_SCENARIO").unwrap_or_default()
}

fn record(fact: &str, value: impl std::fmt::Display) {
    let Some(dir) = facts_dir() else { return };
    let mut file = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(dir.join("facts.tsv"))
        .unwrap();
    writeln!(file, "{}\t{fact}\t{value}", scenario()).unwrap();
}

fn write_file(prefix: &str, text: &str) {
    let Some(dir) = facts_dir() else { return };
    std::fs::write(dir.join(format!("{prefix}-{}.txt", scenario())), text).unwrap();
}

/// A PC-table entry whose block the linker dropped: its address resolves to next to nothing, and
/// its counter can never be reached.
fn is_dropped(pc: &probes::Pc) -> bool {
    pc.address < 4096
}

fn edges() -> usize {
    probes::counters().iter().map(|module| module.len()).sum()
}

/// The counters an input reached, read by the probes, which aren't instrumented: reading them here
/// would move them.
fn reached_by(input: &[u8]) -> Vec<usize> {
    probes::reset();
    let _ = std::hint::black_box(parse(std::hint::black_box(input)));
    probes::reached()
}

fn inputs() -> Vec<Vec<u8>> {
    vec![
        b"nope".to_vec(),
        b"PT\x02\x01".to_vec(),
        encode(&Message::Ping),
        encode(&Message::Data(b"hello".to_vec())),
        encode(&Message::Unchecked(b"hello".to_vec())),
        encode(&Message::Subscribe(b"news".to_vec())),
        encode(&Message::Admin),
        encode(&Message::Close(7)),
        encode(&Message::Shutdown),
    ]
}

#[test]
fn the_callbacks_fire() {
    let _turn = COUNTERS.lock().unwrap();
    let counters = probes::counters();
    let tables = probes::pc_table();
    record("counters_init_calls", probes::init_calls());
    record("modules_counters", counters.len());
    record("modules_pcs", tables.len());
    record("edges", edges());
    record("pcs", tables.iter().map(Vec::len).sum::<usize>());
    let entries = tables.iter().flatten().filter(|pc| pc.function_entry);
    record("function_entries", entries.count());
    let dropped = tables.iter().flatten().filter(|pc| is_dropped(pc)).count();
    record("pcs_dropped_by_the_linker", dropped);
    let lengths_match = counters
        .iter()
        .zip(&tables)
        .all(|(module, table)| module.len() == table.len());
    record("pcs_match_counters", lengths_match);
}

#[test]
fn inputs_reach_different_edges() {
    let _turn = COUNTERS.lock().unwrap();
    if edges() == 0 {
        record("distinct_inputs_reached", "no counters");
        return;
    }
    let reached: Vec<Vec<usize>> = inputs().iter().map(|i| reached_by(i)).collect();
    let distinct: BTreeSet<_> = reached.iter().collect();
    record(
        "distinct_inputs_reached",
        format!("{} of {}", distinct.len(), reached.len()),
    );
    // The same input from another call site: this test's own code is a workspace crate's, so it is
    // instrumented too, and `reached_by` inlined into a different caller counts different edges
    // around the call. A library's loop is a dependency, left alone, so this is the spike's.
    let data = &inputs()[3];
    record(
        "same_input_from_another_call_site",
        reached_by(data) == reached[3],
    );
    // The same input from one call site, again and again. In a debug build std's inlined checks
    // are compiled into the parser, instrumented, and `copy_nonoverlapping`'s overlap check
    // branches on which address is higher: seen once while writing this, so it is counted here.
    let tries: BTreeSet<Vec<usize>> = (0..32).map(|_| reached_by(data)).collect();
    record("same_input_32_tries_distinct_edge_sets", tries.len());
}

/// The counters are the process's, not the thread's: another test's thread moves them.
#[test]
fn another_thread_moves_the_counters() {
    let _turn = COUNTERS.lock().unwrap();
    if edges() == 0 {
        record("another_thread_moves_counters", "no counters");
        return;
    }
    probes::reset();
    std::thread::spawn(|| parse(&encode(&Message::Ping)))
        .join()
        .unwrap()
        .unwrap();
    record(
        "another_thread_moves_counters",
        !probes::reached().is_empty(),
    );
}

/// Finds the counter of the checksum's loop, the one that counts one more for each byte more, and
/// reads it after more turns than a byte holds.
#[test]
fn counters_wrap_at_256() {
    let _turn = COUNTERS.lock().unwrap();
    if edges() == 0 {
        record("loop_counter_after_n_turns", "no counters");
        return;
    }
    let counted = |length: usize| {
        let input = encode(&Message::Data(vec![1; length]));
        probes::reset();
        let _ = std::hint::black_box(parse(std::hint::black_box(&input)));
        probes::snapshot()
    };
    let (at_100, at_101) = (counted(100), counted(101));
    let Some(index) = (0..at_100.len()).find(|&i| at_100[i] >= 99 && at_101[i] == at_100[i] + 1)
    else {
        record("loop_counter_after_n_turns", "no loop counter found");
        return;
    };
    let mut seen = String::new();
    for length in [100usize, 255, 256, 257, 300, 512] {
        let _ = write!(seen, "{length}->{} ", counted(length)[index]);
    }
    record("loop_counter_after_n_turns", seen.trim_end());
    let (at_255, at_300) = (counted(255)[index], counted(300)[index]);
    let verdict = match (at_255, at_300) {
        (_, 255) => "saturates",
        (high, low) if low < high => "wraps",
        _ => "neither",
    };
    record("loop_counter_past_255", verdict);
}

#[test]
fn compares_carry_the_constants() {
    let _turn = COUNTERS.lock().unwrap();
    let crafted: Vec<Vec<u8>> = vec![
        b"PT\x03\x01PINX".to_vec(),
        b"PT\x03\x02\x00\x01A\x00\x00\x00\x00".to_vec(),
        b"PT\x03\x10hello world 123".to_vec(),
        b"PT\x03\x7f\x00\x00\x00\x00\x00\x00\x00\x01".to_vec(),
    ];
    let mut kept = Vec::new();
    let mut capped = 0;
    for input in &crafted {
        probes::arm_compares(true);
        let _ = std::hint::black_box(parse(std::hint::black_box(input)));
        let these = probes::take_compares();
        probes::arm_compares(false);
        capped += usize::from(these.len() == 64);
        kept.extend(these);
    }
    let values: BTreeSet<u64> = kept.iter().flat_map(|c| [c.left, c.right]).collect();
    let has = |value: u64| values.contains(&value);
    let topic_head = u64::from_le_bytes(ADMIN_TOPIC[..8].try_into().unwrap());
    let topic_head_be = u64::from_be_bytes(ADMIN_TOPIC[..8].try_into().unwrap());
    record("compares_kept", kept.len());
    record(
        "compares_constant",
        kept.iter().filter(|c| c.constant).count(),
    );
    record(
        "inputs_past_64_compares",
        format!("{capped} of {}", crafted.len()),
    );
    record("cmp_byte_P", has(u64::from(b'P')));
    record("cmp_version_3", has(3));
    record(
        "cmp_match_cases_1_2_16_127",
        [1, 2, 16, 127].iter().all(|v| has(*v)),
    );
    // The constants are read big-endian: an optimised build compares the loaded word with the
    // constant byte-swapped instead of swapping the word.
    let found = |written: u64, swapped: u64| match (has(written), has(swapped)) {
        (true, _) => "as written",
        (false, true) => "byte-swapped",
        (false, false) => "no",
    };
    let unchecked_swapped = u64::from(UNCHECKED.swap_bytes());
    record(
        "cmp_u32_unchecked",
        found(u64::from(UNCHECKED), unchecked_swapped),
    );
    record("cmp_u64_shutdown", found(SHUTDOWN, SHUTDOWN.swap_bytes()));
    let ping_le = u64::from(u32::from_le_bytes(*b"PING"));
    let ping_be = u64::from(u32::from_be_bytes(*b"PING"));
    record("cmp_4_byte_slice_PING", has(ping_le) || has(ping_be));
    record("cmp_slice_length_15", has(15));
    record(
        "cmp_15_byte_slice_topic",
        has(topic_head) || has(topic_head_be),
    );
    let mut listing = String::new();
    for compare in &kept {
        let _ = writeln!(listing, "{compare:?}");
    }
    write_file("compares", &listing);
}

/// The ids, written for `run.sh` to compare: each PC as an offset from `parse`, so a run's
/// address-space layout doesn't move it; the raw addresses beside them; and the counters each of
/// the fixed inputs reached.
#[test]
fn ids_are_written() {
    let _turn = COUNTERS.lock().unwrap();
    let base = parse as fn(&[u8]) -> Result<Message, parser::Error> as usize;
    let mut offsets = String::new();
    let mut raw = String::new();
    for (module, table) in probes::pc_table().iter().enumerate() {
        let _ = writeln!(offsets, "module {module}: {} pcs", table.len());
        for pc in table {
            let entry = u8::from(pc.function_entry);
            if is_dropped(pc) {
                let _ = writeln!(offsets, "dropped {entry}");
            } else {
                let offset = pc.address as i128 - base as i128;
                let _ = writeln!(offsets, "{offset} {entry}");
            }
            let _ = writeln!(raw, "{:x}", pc.address);
        }
    }
    write_file("ids", &offsets);
    write_file("raw", &raw);
    let mut hits = String::new();
    for input in inputs() {
        let reached = reached_by(&input);
        let _ = writeln!(hits, "{:?}", reached);
    }
    write_file("hits", &hits);
}
