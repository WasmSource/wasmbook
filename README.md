# 《云原生新范式：WebAssembly 驱动的架构变革》随书配套代码仓库

本仓库为电子工业出版社出版专著 **《云原生新范式：WebAssembly 驱动的架构变革》**（李钰磊 编著）的官方配套源码与多架构实验实训工程（公开仓库地址：https://github.com/wasmsource/wasmbook）。

## 目录导览

- [`code/setup_ubuntu.sh`](code/setup_ubuntu.sh)：Linux（`x86_64` Ubuntu / 银河麒麟 & `aarch64` RK3588）工具链一键安装脚本
- [`code/setup_windows.ps1`](code/setup_windows.ps1)：Windows 11 工具链一键配置脚本
- [`code/src/`](code/src/)：零外部网络依赖的 Rust 核心逻辑与离线单测工作区（第 5～8 章）
- [`code/labs/`](code/labs/)：完整端到端实战与基准评测套件（第 2 章冷启动/内存/吞吐压测、第 5 章 Spin Serverless、第 6 章 Envoy TinyGo 插件、第 7 章 Kubernetes `runwasi` 混部、第 8/10 章 Wasmtime 组件宿主与火焰图、第 9 章 MCP Agent 安全沙箱及跨物理指令集确定性核验探针）

详细构建、测试与实验复现步骤请参阅 [`code/README.md`](code/README.md)。

## 开源许可

本仓库源码采用 [MIT License](LICENSE) 开源授权。
