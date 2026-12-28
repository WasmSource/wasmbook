// 第 9 章 9.3.3 节：带域名白名单、私网 SSRF 拦截与确定性录制回放钩子的 Agent 工具沙箱宿主
use anyhow::Result;
use std::collections::HashSet;
use url::Url;

pub struct CapabilityPolicy {
    allowed_domains: HashSet<String>,
}

impl CapabilityPolicy {
    pub fn new<I: IntoIterator<Item = &'static str>>(domains: I) -> Self {
        Self {
            allowed_domains: domains.into_iter().map(str::to_owned).collect(),
        }
    }

    pub fn validate_outbound_url(&self, raw_url: &str) -> std::result::Result<Url, String> {
        let parsed = Url::parse(raw_url).map_err(|e| format!("invalid url: {e}"))?;
        if parsed.scheme() != "https" {
            return Err(format!("only https:// is permitted, got {}", parsed.scheme()));
        }
        let host = parsed
            .host_str()
            .ok_or_else(|| "missing host in url".to_string())?;
        // 阻断云主机元数据端点与回环私网（防 SSRF）
        if host == "169.254.169.254" || host == "localhost" || host.starts_with("127.") || host.starts_with("10.") {
            return Err(format!("blocked private/metadata host: {host}"));
        }
        if !self.allowed_domains.contains(host) {
            return Err(format!("domain '{host}' is not in capability allowlist"));
        }
        Ok(parsed)
    }
}

fn main() -> Result<()> {
    let policy = CapabilityPolicy::new(["docs.wasmtime.dev", "webassembly.org"]);
    println!(
        "Allowlisted check: {:?}",
        policy.validate_outbound_url("https://docs.wasmtime.dev/stability-tiers.html").map(|u| u.to_string())
    );
    println!(
        "SSRF metadata check: {:?}",
        policy.validate_outbound_url("https://169.254.169.254/latest/meta-data/")
    );
    Ok(())
}
