wit_bindgen::generate!({
    path: "../wit",
    world: "plugin",
});

use exports::wasmbook::log_processor::processor::Guest;
use wasmbook::log_processor::host_api;
use wasmbook::log_processor::types::{LogEntry, LogLevel, ProcessResult};

struct SanitizerPlugin;

fn redact_tokens(input: &str) -> String {
    input
        .split_whitespace()
        .map(|tok| {
            if tok.contains('@') && tok.contains('.') {
                "[REDACTED_EMAIL]".to_string()
            } else if tok.starts_with("sk-") && tok.len() >= 12 {
                "[REDACTED_SECRET]".to_string()
            } else {
                tok.to_string()
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

impl Guest for SanitizerPlugin {
    fn process(mut entry: LogEntry) -> ProcessResult {
        if matches!(entry.level, LogLevel::Debug) {
            return ProcessResult::Drop;
        }
        if entry.message.len() > 65_536 {
            return ProcessResult::Rejected("payload exceeds 64KiB safety limit".to_string());
        }
        entry.message = redact_tokens(&entry.message);
        for attr in &mut entry.attributes {
            if attr.key.eq_ignore_ascii_case("authorization") || attr.key.contains("secret") {
                attr.value = "[REDACTED]".to_string();
            }
        }
        host_api::log(LogLevel::Info, &format!("sanitized log from {}", entry.source));
        ProcessResult::Keep(entry)
    }
}

export!(SanitizerPlugin);
