//! 第 7 章：Kubernetes Wasm 工作负载示例
//!
//! 编译为 `wasm32-wasip1` 后，可通过 buildah 或 Docker Buildx 打包为
//! `platform: wasi/wasm` 的单层 OCI 镜像，交由集群中的 containerd-shim-wasmtime 运行。

use std::env;

fn evaluate_submission(input: &str) -> u64 {
    input
        .split(',')
        .filter_map(|s| s.trim().parse::<u64>().ok())
        .sum()
}

fn main() {
    let task_id = env::var("TASK_ID").unwrap_or_else(|_| "sandbox-demo-001".to_string());
    let payload = env::var("TASK_INPUT").unwrap_or_else(|_| "10,20,30,40".to_string());
    let sum = evaluate_submission(&payload);

    println!(
        r#"{{"task_id":"{}","arch":"wasm32-wasip1","sum":{},"status":"completed"}}"#,
        task_id, sum
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sums_numeric_fields_cleanly() {
        assert_eq!(evaluate_submission("10, 20, 30, 40"), 100);
        assert_eq!(evaluate_submission("invalid, 7, 8"), 15);
    }
}
