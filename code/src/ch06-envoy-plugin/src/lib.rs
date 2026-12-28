//! 第 6 章：Envoy 网关 Bearer 鉴权过滤器核心决策逻辑（Rust 对照版）
//!
//! 正文第 6.3 节使用 TinyGo + Proxy-Wasm Go SDK 演示完整的 Envoy 嵌入构建；
//! 本模块提供等价的 Rust 鉴权状态机与常量时间 Token 比对实现，便于跨语言对照。

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FilterAction {
    /// 放行请求，并向上游追加已认证客户端标识头
    Continue { client_id: String },
    /// 直接在网关侧短路拒绝请求
    LocalReply { status: u16, body: &'static str },
}

/// 常量时间字节比较，避免 Token 校验引入时序侧信道
pub fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (&x, &y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

/// 对传入的 HTTP 请求路径与 Authorization 头执行鉴权判定
pub fn on_http_request_headers(
    path: &str,
    authorization: Option<&str>,
    expected_token: &str,
) -> FilterAction {
    if path == "/healthz" || path == "/readyz" {
        return FilterAction::Continue {
            client_id: "probe".to_string(),
        };
    }

    let Some(raw) = authorization else {
        return FilterAction::LocalReply {
            status: 401,
            body: "missing authorization header",
        };
    };

    let Some(token) = raw.strip_prefix("Bearer ") else {
        return FilterAction::LocalReply {
            status: 401,
            body: "invalid authorization scheme",
        };
    };

    if constant_time_eq(token.trim().as_bytes(), expected_token.as_bytes()) {
        FilterAction::Continue {
            client_id: "verified-service".to_string(),
        }
    } else {
        FilterAction::LocalReply {
            status: 403,
            body: "forbidden: invalid token",
        }
    }
}

/// 导出供 Wasm 运行时直接调用的线性内存鉴权入口（返回准入 HTTP 状态码：200 / 401 / 403）
///
/// # Safety
/// 调用方须保证传入的三个 `(ptr, len)` 切片均位于当前实例合法的线性内存边界之内。
#[no_mangle]
pub unsafe extern "C" fn evaluate_bearer_auth(
    path_ptr: *const u8,
    path_len: usize,
    auth_ptr: *const u8,
    auth_len: usize,
    expected_ptr: *const u8,
    expected_len: usize,
) -> i32 {
    let Ok(path) = core::str::from_utf8(core::slice::from_raw_parts(path_ptr, path_len)) else {
        return 400;
    };
    let Ok(expected) =
        core::str::from_utf8(core::slice::from_raw_parts(expected_ptr, expected_len))
    else {
        return 500;
    };
    let auth = if auth_ptr.is_null() || auth_len == 0 {
        None
    } else {
        match core::str::from_utf8(core::slice::from_raw_parts(auth_ptr, auth_len)) {
            Ok(v) => Some(v),
            Err(_) => return 401,
        }
    };

    match on_http_request_headers(path, auth, expected) {
        FilterAction::Continue { .. } => 200,
        FilterAction::LocalReply { status, .. } => i32::from(status),
    }
}

/// 导出零参自检探针，便于 `wasmtime run --invoke auth_filter_self_check` 快速核验编译产物
#[no_mangle]
pub extern "C" fn auth_filter_self_check() -> i32 {
    let ok = matches!(
        on_http_request_headers("/api/orders", Some("Bearer token-01"), "token-01"),
        FilterAction::Continue { .. }
    );
    let denied = matches!(
        on_http_request_headers("/api/orders", Some("Bearer forged"), "token-01"),
        FilterAction::LocalReply { status: 403, .. }
    );
    if ok && denied { 200 } else { 500 }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bypasses_health_probe() {
        let act = on_http_request_headers("/healthz", None, "secret-123");
        assert_eq!(
            act,
            FilterAction::Continue {
                client_id: "probe".into()
            }
        );
    }

    #[test]
    fn rejects_missing_or_malformed_header() {
        assert_eq!(
            on_http_request_headers("/api/orders", None, "secret-123"),
            FilterAction::LocalReply {
                status: 401,
                body: "missing authorization header"
            }
        );
        assert_eq!(
            on_http_request_headers("/api/orders", Some("Basic abc"), "secret-123"),
            FilterAction::LocalReply {
                status: 401,
                body: "invalid authorization scheme"
            }
        );
    }

    #[test]
    fn validates_bearer_token_in_constant_time() {
        assert_eq!(
            on_http_request_headers("/api/orders", Some("Bearer secret-123"), "secret-123"),
            FilterAction::Continue {
                client_id: "verified-service".into()
            }
        );
        assert_eq!(
            on_http_request_headers("/api/orders", Some("Bearer wrong-token"), "secret-123"),
            FilterAction::LocalReply {
                status: 403,
                body: "forbidden: invalid token"
            }
        );
    }
}
