// 第 2 章 2.3.4 节：纯算术循环稳态吞吐基准（双向 black_box 防死代码消除）
use std::hint::black_box;
use std::time::Instant;

fn checksum(rounds: u64) -> u64 {
    let mut state: u64 = 0xcbf29ce484222325;
    for i in 0..rounds {
        state ^= i.wrapping_mul(0x100000001b3);
        state = state.rotate_left(13).wrapping_mul(0x9e3779b97f4a7c15);
    }
    state
}

fn main() {
    let start = Instant::now();
    let res = checksum(black_box(200_000_000));
    println!(
        "{{\"checksum\":{},\"elapsed_ms\":{:.3}}}",
        black_box(res),
        start.elapsed().as_secs_f64() * 1000.0
    );
}
