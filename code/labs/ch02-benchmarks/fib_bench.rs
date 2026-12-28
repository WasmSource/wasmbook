// 第 2 章 2.3.4 节：冷启动端到端对比基准负载（无外部网络 I/O 干扰）
fn fib(n: u64) -> u64 {
    match n {
        0 => 0,
        1 => 1,
        _ => fib(n - 1) + fib(n - 2),
    }
}

fn main() {
    println!("fib(30) = {}", std::hint::black_box(fib(std::hint::black_box(30))));
}
