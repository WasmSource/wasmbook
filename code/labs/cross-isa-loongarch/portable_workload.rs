// 跨三大指令集（x86_64 / aarch64 / loongarch64）零重编可移植性与确定性校验负载
// 一次编译产出 portable_workload.wasm，三套物理指令集运行同一二进制字节流并核对输出哈希。
fn fnv1a_64(rounds: u64) -> u64 {
    let mut state: u64 = 0xcbf29ce484222325;
    for i in 0..rounds {
        state ^= i.wrapping_mul(0x100000001b3);
        state = state.rotate_left(13).wrapping_mul(0x9e3779b97f4a7c15);
    }
    state
}

fn fib(n: u64) -> u64 {
    match n {
        0 => 0,
        1 => 1,
        _ => fib(n - 1) + fib(n - 2),
    }
}

fn ieee754_det_probe() -> u64 {
    let mut acc: f64 = 1.0;
    for k in 1..=10_000 {
        acc = (acc * 1.0000001192092896_f64 + (k as f64).sqrt()) * 0.5_f64;
    }
    acc.to_bits()
}

fn main() {
    let hash = fnv1a_64(std::hint::black_box(5_000_000));
    let f30 = fib(std::hint::black_box(30));
    let f64_bits = ieee754_det_probe();
    println!(
        "{{\"workload\":\"wasmbook-3isa-v1\",\"fnv1a64\":\"0x{:016x}\",\"fib30\":{},\"ieee754_bits\":\"0x{:016x}\",\"status\":\"ok\"}}",
        hash, f30, f64_bits
    );
}
