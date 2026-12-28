# 随书配套代码仓库（Companion Engineering Repository）

本目录提供《云原生新范式：WebAssembly 驱动的架构变革》全书核心章节的可编译、可验证工程代码。为同时兼顾**离线极速自测**与**联网全栈生产级实验**，代码库采用双层目录组织：

## 目录结构

```text
code/
├── setup_ubuntu.sh                 # Linux 多架构（x86_64 Ubuntu/Kylin & aarch64 RK3588）工具链一键安装脚本
├── setup_windows.ps1               # Windows 11 环境工具链安装脚本
├── src/                            # 第一层：零外部网络依赖的 Rust 核心逻辑与单测工作区（离线即跑）
│   ├── Cargo.toml
│   ├── ch05-serverless-demo/       # 第 5 章：Serverless HTTP 路由与响应构造纯逻辑及单测
│   ├── ch06-envoy-plugin/          # 第 6 章：网关令牌常量时间比对与防伪造头覆盖逻辑（Rust 版）
│   ├── ch07-k8s-wasm-app/          # 第 7 章：Kubernetes runwasi 批处理工作负载（编译为 wasm32-wasip1）
│   └── ch08-plugin-example/        # 第 8 章：日志脱敏逻辑与 WIT 契约定义
└── labs/                           # 第二层：对接上游生态 SDK 的完整端到端实战与多架构实测工程
    ├── ch02-benchmarks/            # 第 2 章 2.3.4：Docker vs Wasmtime JIT/AOT 冷启动、RSS 与吞吐多架构压测套件
    ├── ch05-spin-http/             # 第 5 章 5.3：完整 Fermyon Spin HTTP 函数组件与结构化日志工程
    ├── ch06-envoy-tinygo/          # 第 6 章 6.3：基于 proxy-wasm-go-sdk 的 TinyGo 鉴权插件、proxytest 单测与 envoy.yaml
    ├── ch07-k8s-runwasi/           # 第 7 章 7.3：单层 wasi/wasm 多阶段 Dockerfile 与 RuntimeClass 混部清单
    ├── ch08-component-plugin/      # 第 8 章 8.3 & 第 10 章 10.3：Wasmtime 27 组件模型双端工程（含 Fuel/InstancePre/JitDump）
    ├── ch09-mcp-tool-sandbox/      # 第 9 章 9.3：面向 MCP / Agent 的 WIT 工具契约与防 SSRF 域名白名单宿主
    └── cross-isa-loongarch/        # 跨物理指令集（x86_64 与 aarch64 真机已实测，附 loongarch64 探针）同二进制确定性验证套件
```

## 快速验证指南

### 1. 离线核心工作区验证（无需外网）

```bash
cd code/src
cargo test
cargo build --release --target wasm32-wasip1
wasmtime run --env TASK_ID=demo-01 --env TASK_INPUT=10,20,30 \
  target/wasm32-wasip1/release/ch07-k8s-wasm-app.wasm
```

### 2. 端到端全栈工程与基准压测验证（联网 Linux 实验机）

- **第 2 章实测基准采集**：`bash code/labs/ch02-benchmarks/run_benchmarks.sh`（自动输出 `measured_results.json`）
- **第 5 章 Spin 函数**：`cd code/labs/ch05-spin-http && spin build && spin up`
- **第 6 章 Envoy 插件**：`cd code/labs/ch06-envoy-tinygo && go test ./... && tinygo build -o filter.wasm -scheduler=none -target=wasi ./...`
- **第 7 章单层 `wasi/wasm` OCI 镜像构建**：`docker buildx build --platform wasi/wasm -f code/labs/ch07-k8s-runwasi/Dockerfile.wasm -t ch07-wasm-app:0.1.0 code/src`
- **第 8/10 章组件宿主与火焰图**：
  ```bash
  cd code/labs/ch08-component-plugin
  cargo build --release -p log-processor-plugin --target wasm32-wasip2
  cargo run --release -p log-processor-host -- target/wasm32-wasip2/release/log_processor_plugin.wasm
  ```
