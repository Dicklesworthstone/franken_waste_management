//! Run only on a native Linux worker in the release profile, in a test process of its own.
use super::*;
use std::hint::black_box;
use std::process::Command;

fn peak_kib() -> usize {
    let status = std::fs::read_to_string("/proc/self/status").unwrap();
    status
        .lines()
        .find_map(|row| row.strip_prefix("VmHWM:"))
        .unwrap()
        .split_whitespace()
        .next()
        .unwrap()
        .parse()
        .unwrap()
}

fn timed(rows: &[F3Market], method: Method<'_>) -> u128 {
    let now = Instant::now();
    let report = evaluate(black_box(rows), POLICY, method).unwrap();
    black_box(report);
    now.elapsed().as_nanos()
}

fn percentiles(mut samples: [u128; 100]) -> [u128; 3] {
    samples.sort_unstable();
    [samples[49], samples[94], samples[98]]
}

#[test]
fn native_pair_timings() {
    let rustc = Command::new("rustc").arg("-vV").output().unwrap();
    assert!(rustc.status.success());
    let flags = option_env!("CARGO_ENCODED_RUSTFLAGS").unwrap_or("unspecified");
    let mut sources = Sha256::new();
    sources.update(include_bytes!("../../../f3_eval.rs"));
    sources.update(include_bytes!("../../resampling.rs"));
    sources.update(include_bytes!("../tests.rs"));
    sources.update(include_bytes!("benchmark.rs"));
    println!(
        "BD229-WORKER {}",
        serde_json::json!({
            "rustc": String::from_utf8(rustc.stdout).unwrap(),
            "arch": std::env::consts::ARCH, "profile": "release",
            "rustflags": flags, "sources_sha256":format!("{:x}",sources.finalize()),
            "iterations":100,"warmup":10,
            "cache_bytes":std::mem::size_of::<Pairs>(),
            "trace_bytes":DRAWS*std::mem::size_of::<Counts>(),
        })
    );
    for (family, ..) in CASES {
        let rows = roster(family);
        let (original, trace) = replay_f3_pairs(&rows, POLICY).unwrap();
        assert_eq!(trace.len(), DRAWS);
        assert_eq!(original, evaluate(&rows, POLICY, Method::Cached).unwrap());
        for _ in 0..10 {
            timed(&rows, Method::Direct);
            timed(&rows, Method::Cached);
        }
        let before = peak_kib();
        let mut direct = [0; 100];
        let mut cached = [0; 100];
        for i in 0..100 {
            if i % 2 == 0 {
                direct[i] = timed(&rows, Method::Direct);
                cached[i] = timed(&rows, Method::Cached);
            } else {
                cached[i] = timed(&rows, Method::Cached);
                direct[i] = timed(&rows, Method::Direct);
            }
        }
        let after = peak_kib();
        let a = percentiles(direct);
        let b = percentiles(cached);
        let benefit = b[0] * 10 <= a[0] * 8 && b[1] * 10 <= a[1] * 9 && b[2] <= a[2];
        println!(
            "BD229-TIMING {}",
            serde_json::json!({
                "family":family, "direct_ns":direct.as_slice(),"cached_ns":cached.as_slice(),
                "direct_p50_p95_p99_ns": a, "cached_p50_p95_p99_ns": b, "meets_latency_target":benefit,
                "peak_kib_before":before,"peak_kib_after":after,
            })
        );
    }
}
