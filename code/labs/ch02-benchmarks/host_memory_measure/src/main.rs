use anyhow::Result;
use serde::Serialize;
use std::time::Instant;
use wasmtime::*;
use wasmtime_wasi::preview1::{self, WasiP1Ctx};
use wasmtime_wasi::WasiCtxBuilder;

struct State {
    wasi: WasiP1Ctx,
}

#[derive(Serialize)]
struct InProcessMetrics {
    initial_linear_memory_pages: u64,
    initial_linear_memory_kib: u64,
    instantiate_p50_us: f64,
    instantiate_p95_us: f64,
    host_vmrss_kib_1_instance: u64,
    host_vmrss_kib_100_instances: u64,
    marginal_kib_per_instance: f64,
}

fn read_vmrss_kib() -> u64 {
    if let Ok(status) = std::fs::read_to_string("/proc/self/status") {
        for line in status.lines() {
            if let Some(rest) = line.strip_prefix("VmRSS:") {
                if let Some(num) = rest.split_whitespace().next() {
                    return num.parse().unwrap_or(0);
                }
            }
        }
    }
    0
}

fn main() -> Result<()> {
    let wasm_path = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "../fib.wasm".to_string());

    let engine = Engine::default();
    let cwasm_bytes = Module::from_file(&engine, &wasm_path)?.serialize()?;
    let module = unsafe { Module::deserialize(&engine, &cwasm_bytes)? };

    let mut linker: Linker<State> = Linker::new(&engine);
    preview1::add_to_linker_sync(&mut linker, |s| &mut s.wasi)?;

    // 1. Measure in-process AOT instantiate latency over 50 iterations
    let mut samples_us = Vec::with_capacity(50);
    let mut initial_pages = 0;
    for _ in 0..50 {
        let t0 = Instant::now();
        let mut store = Store::new(
            &engine,
            State {
                wasi: WasiCtxBuilder::new().build_p1(),
            },
        );
        let instance = linker.instantiate(&mut store, &module)?;
        samples_us.push(t0.elapsed().as_secs_f64() * 1_000_000.0);
        if initial_pages == 0 {
            if let Some(mem) = instance.get_memory(&mut store, "memory") {
                initial_pages = mem.size(&store);
            }
        }
    }
    samples_us.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let p50 = samples_us[samples_us.len() / 2];
    let p95 = samples_us[(samples_us.len() * 95) / 100];

    // 2. Measure 1 instance vs 100 live instances RSS
    let mut live = Vec::with_capacity(100);
    {
        let mut s = Store::new(&engine, State { wasi: WasiCtxBuilder::new().build_p1() });
        let inst = linker.instantiate(&mut s, &module)?;
        live.push((s, inst));
    }
    let rss_1 = read_vmrss_kib();
    for _ in 1..100 {
        let mut s = Store::new(&engine, State { wasi: WasiCtxBuilder::new().build_p1() });
        let inst = linker.instantiate(&mut s, &module)?;
        live.push((s, inst));
    }
    let rss_100 = read_vmrss_kib();
    std::hint::black_box(&live);

    let out = InProcessMetrics {
        initial_linear_memory_pages: initial_pages,
        initial_linear_memory_kib: initial_pages * 64,
        instantiate_p50_us: (p50 * 10.0).round() / 10.0,
        instantiate_p95_us: (p95 * 10.0).round() / 10.0,
        host_vmrss_kib_1_instance: rss_1,
        host_vmrss_kib_100_instances: rss_100,
        marginal_kib_per_instance: ((rss_100.saturating_sub(rss_1)) as f64 / 99.0 * 10.0).round() / 10.0,
    };
    println!("{}", serde_json::to_string_pretty(&out)?);
    Ok(())
}
