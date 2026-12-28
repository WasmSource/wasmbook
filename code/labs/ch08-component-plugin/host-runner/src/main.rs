use anyhow::{Context, Result};
use std::collections::HashMap;
use std::sync::{Arc, RwLock};
use wasmtime::component::{bindgen, Component, Linker, ResourceTable};
use wasmtime::{Config, Engine, ProfilingStrategy, Store, StoreLimits, StoreLimitsBuilder, Trap, WasmBacktrace};
use wasmtime_wasi::{WasiCtx, WasiCtxBuilder, WasiView};

bindgen!({
    path: "../wit",
    world: "plugin",
});

use wasmbook::log_processor::types::{Attribute, LogEntry, LogLevel, ProcessResult};

struct HostState {
    tenant_id: String,
    wasi: WasiCtx,
    table: ResourceTable,
    limits: StoreLimits,
}

impl WasiView for HostState {
    fn table(&mut self) -> &mut ResourceTable {
        &mut self.table
    }
    fn ctx(&mut self) -> &mut WasiCtx {
        &mut self.wasi
    }
}

// wit-bindgen 0.36 会为仅含类型的 interface 生成空的 types::Host，
// store 的数据类型必须实现它，否则 add_to_linker 无法通过。
impl wasmbook::log_processor::types::Host for HostState {}

impl wasmbook::log_processor::host_api::Host for HostState {
    fn log(&mut self, level: LogLevel, msg: String) {
        if msg.len() <= 512 {
            println!("[host-audit tenant={} level={:?}] {}", self.tenant_id, level, msg);
        }
    }
}

pub struct TenantPluginRegistry {
    engine: Engine,
    linker: Arc<Linker<HostState>>,
    routes: RwLock<HashMap<String, Arc<PluginPre<HostState>>>>,
}

impl TenantPluginRegistry {
    pub fn new(enable_jitdump: bool) -> Result<Self> {
        let mut config = Config::new();
        config.wasm_component_model(true);
        config.consume_fuel(true);
        if enable_jitdump {
            config.profiler(ProfilingStrategy::JitDump);
        }
        let engine = Engine::new(&config)?;
        let mut linker: Linker<HostState> = Linker::new(&engine);
        // rustc 1.100 自带的 wasip2 适配器会导入
        // wasi:cli/exit.exit-with-code。Wasmtime 27 把这个函数标成
        // @unstable(feature = cli-exit-with-code)，默认链接器不提供，
        // 实例化会在链接期直接失败。
        let mut wasi_opts =
            wasmtime_wasi::bindings::sync::LinkOptions::default();
        wasi_opts.cli_exit_with_code(true);
        wasmtime_wasi::add_to_linker_with_options_sync(
            &mut linker,
            &wasi_opts,
        )?;
        Plugin::add_to_linker(&mut linker, |s: &mut HostState| s)?;
        Ok(Self {
            engine,
            linker: Arc::new(linker),
            routes: RwLock::new(HashMap::new()),
        })
    }

    pub fn hot_reload(&self, tenant_id: &str, wasm_bytes: &[u8]) -> Result<()> {
        let component = Component::new(&self.engine, wasm_bytes)
            .context("failed to compile component")?;
        let instance_pre = self
            .linker
            .instantiate_pre(&component)
            .context("link-time capability check rejected component")?;
        let plugin_pre = Arc::new(PluginPre::new(instance_pre)?);
        self.routes
            .write()
            .expect("lock poisoned")
            .insert(tenant_id.to_owned(), plugin_pre);
        Ok(())
    }

    pub fn execute_batch(&self, tenant_id: &str, entries: &[LogEntry], fuel_per_call: u64) -> Result<Vec<ProcessResult>> {
        let plugin_pre = self
            .routes
            .read()
            .expect("lock poisoned")
            .get(tenant_id)
            .cloned()
            .with_context(|| format!("unknown tenant {tenant_id}"))?;

        let state = HostState {
            tenant_id: tenant_id.to_owned(),
            // 默认零预打开目录、零环境变量、零网络白名单
            wasi: WasiCtxBuilder::new().build(),
            table: ResourceTable::new(),
            limits: StoreLimitsBuilder::new()
                .memory_size(16 * 1024 * 1024)
                // WASI p2 适配器本身会再实例化若干组件，2 个实例不够
                .instances(16)
                .build(),
        };
        let mut store = Store::new(&self.engine, state);
        store.limiter(|s| &mut s.limits);
        // rustc 1.100 的 wasip2 组件在 instantiate 时就跑
        // _initialize。此时燃料仍是 0，适配器会直接报燃料耗尽。
        store.set_fuel(fuel_per_call)?;

        let instance = plugin_pre.instantiate(&mut store)?;
        let mut results = Vec::with_capacity(entries.len());
        for entry in entries {
            store.set_fuel(fuel_per_call)?;
            match instance
                .wasmbook_log_processor_processor()
                .call_process(&mut store, entry)
            {
                Ok(res) => results.push(res),
                Err(err) => {
                    if let Some(trap) = err.downcast_ref::<Trap>() {
                        eprintln!("deterministic trap caught: {trap:?}");
                    }
                    if let Some(bt) = err.downcast_ref::<WasmBacktrace>() {
                        for (idx, frame) in bt.frames().iter().enumerate() {
                            eprintln!("  wasm frame #{idx}: {:?}", frame.func_name());
                        }
                    }
                    return Err(err);
                }
            }
        }
        Ok(results)
    }
}

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    let wasm_path = args
        .get(1)
        .map(String::as_str)
        .unwrap_or("target/wasm32-wasip2/release/log_processor_plugin.wasm");
    let profile_loop = args.iter().any(|a| a == "--profile-jitdump");
    let iterations: usize = if profile_loop { 50_000 } else { 1 };

    let registry = TenantPluginRegistry::new(profile_loop)?;
    let bytes = std::fs::read(wasm_path)
        .with_context(|| format!("failed to read {wasm_path}"))?;
    registry.hot_reload("tenant-alpha", &bytes)?;

    let batch = vec![
        LogEntry {
            timestamp: 1_764_640_000,
            level: LogLevel::Info,
            source: "checkout-api".to_string(),
            message: "customer alice@example.com authenticated with token sk-live1234567890".to_string(),
            attributes: vec![Attribute {
                key: "authorization".to_string(),
                value: "Bearer top-secret".to_string(),
            }],
        },
        LogEntry {
            timestamp: 1_764_640_001,
            level: LogLevel::Debug,
            source: "checkout-api".to_string(),
            message: "verbose debug trace".to_string(),
            attributes: vec![],
        },
    ];

    for i in 0..iterations {
        let out = registry.execute_batch("tenant-alpha", &batch, 2_000_000)?;
        if i == 0 {
            println!("processed {} entries -> {:?}", out.len(), out);
        }
    }
    Ok(())
}
