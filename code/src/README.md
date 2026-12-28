# Wasmbook Rust 示例工程

本目录为随书配套的 Rust Workspace，包含第 5～8 章核心业务逻辑的无外部网络依赖自包含实现，可直接用于本地单元测试、WASI 编译与运行时验证。

## 目录结构

```text
src/
├── ch05-serverless-demo/    # 第 5 章：Serverless HTTP 请求路由与响应构造
├── ch06-envoy-plugin/       # 第 6 章：网关插件 Bearer Token 常量时间校验与头注入
├── ch07-k8s-wasm-app/       # 第 7 章：Kubernetes Wasm 沙箱任务负载可执行模块
└── ch08-plugin-example/     # 第 8 章：日志过滤与敏感字段脱敏插件及 WIT 契约定义
```

## 构建要求

- Rust 1.82+
- Wasm 编译目标：`rustup target add wasm32-wasip1 wasm32-wasip2 wasm32-unknown-unknown`
- 运行时与契约工具：`wasmtime`（27.0+）、`wasm-tools`（1.220+）

## 常用命令

```bash
# 运行全部四个场景的单元测试
cargo test

# 编译全部 Wasm 产物
cargo build --release --target wasm32-wasip1

# 在 Wasmtime 中运行第 7 章工作负载示例及各模块自检入口
wasmtime run --env TASK_ID=demo-01 --env TASK_INPUT=10,20,30 \
  target/wasm32-wasip1/release/ch07-k8s-wasm-app.wasm
wasmtime run --invoke health_status_code target/wasm32-wasip1/release/ch05_serverless_demo.wasm
wasmtime run --invoke auth_filter_self_check target/wasm32-wasip1/release/ch06_envoy_plugin.wasm
wasmtime run --invoke log_plugin_self_check target/wasm32-wasip1/release/ch08_plugin_example.wasm

# 用 wasm-tools 校验第 8 章插件的 WIT 契约语法
wasm-tools component wit ch08-plugin-example/wit
```
