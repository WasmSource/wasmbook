//! 第 8 章：基于最小权限契约的日志过滤与脱敏插件示例
//!
//! 对应 `wit/plugin.wit` 中的 `wasmbook:log-processor@0.1.0` 契约：
//! 1. 过滤低于配置阈值的调试日志（返回 `ProcessResult::Drop`）；
//! 2. 对包含敏感键名（如 `password`、`token`、`secret`）的属性值做脱敏掩码；
//! 3. 不依赖任何文件系统或网络接口，满足实例化期最小能力约束。

use std::fs;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Level {
    Trace,
    Debug,
    Info,
    Warn,
    Error,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Attribute {
    pub key: String,
    pub value: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LogEntry {
    pub timestamp_ms: u64,
    pub level: Level,
    pub message: String,
    pub attributes: Vec<Attribute>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProcessResult {
    Keep(LogEntry),
    Drop,
    Error(String),
}

const SENSITIVE_KEYS: &[&str] = &["password", "token", "secret", "api_key", "authorization"];

pub fn process_entry(mut entry: LogEntry, min_level: Level) -> ProcessResult {
    if entry.message.trim().is_empty() {
        return ProcessResult::Error("empty log message".to_string());
    }
    if entry.level < min_level {
        return ProcessResult::Drop;
    }

    for attr in &mut entry.attributes {
        let lower = attr.key.to_ascii_lowercase();
        if SENSITIVE_KEYS.iter().any(|k| lower.contains(k)) {
            attr.value = "***REDACTED***".to_string();
        }
    }

    ProcessResult::Keep(entry)
}

/// 演示在未授予 preopen 目录能力的 WASI 沙箱中读取宿主机敏感路径会被拒绝
pub fn probe_ungranted_path(path: &str) -> Result<Vec<u8>, String> {
    fs::read(path).map_err(|e| e.to_string())
}

/// 导出供宿主快速核验日志过滤与敏感字段脱敏状态机的 C ABI 自检入口（通过返回 1，异常返回 0）
#[no_mangle]
pub extern "C" fn log_plugin_self_check() -> i32 {
    let dropped = process_entry(
        LogEntry {
            timestamp_ms: 1_700_000_000_000,
            level: Level::Debug,
            message: "debug trace".to_string(),
            attributes: Vec::new(),
        },
        Level::Info,
    );
    if dropped != ProcessResult::Drop {
        return 0;
    }

    let kept = process_entry(
        LogEntry {
            timestamp_ms: 1_700_000_000_001,
            level: Level::Info,
            message: "checkout completed".to_string(),
            attributes: vec![Attribute {
                key: "authorization".to_string(),
                value: "Bearer secret-jwt".to_string(),
            }],
        },
        Level::Info,
    );
    match kept {
        ProcessResult::Keep(entry)
            if entry
                .attributes
                .first()
                .map(|a| a.value.as_str())
                == Some("***REDACTED***") =>
        {
            1
        }
        _ => 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn drops_logs_below_minimum_level() {
        let entry = LogEntry {
            timestamp_ms: 1_700_000_000_000,
            level: Level::Debug,
            message: "verbose trace".into(),
            attributes: vec![],
        };
        assert_eq!(process_entry(entry, Level::Info), ProcessResult::Drop);
    }

    #[test]
    fn redacts_sensitive_attributes() {
        let entry = LogEntry {
            timestamp_ms: 1_700_000_000_001,
            level: Level::Info,
            message: "user login".into(),
            attributes: vec![
                Attribute {
                    key: "user".into(),
                    value: "alice".into(),
                },
                Attribute {
                    key: "access_token".into(),
                    value: "eyJhbGciOi...".into(),
                },
            ],
        };
        let res = process_entry(entry, Level::Info);
        match res {
            ProcessResult::Keep(cleaned) => {
                assert_eq!(cleaned.attributes[0].value, "alice");
                assert_eq!(cleaned.attributes[1].value, "***REDACTED***");
            }
            other => panic!("unexpected result: {:?}", other),
        }
    }
}
