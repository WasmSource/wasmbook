//! 第 5 章：Serverless HTTP 函数核心处理逻辑示例
//!
//! 演示无状态 Wasm 函数中的轻量级请求路由、健康检查与响应构造。
//! 在 Fermyon Spin 或 WASI HTTP 宿主中，外层 `incoming-handler` 胶水代码
//! 将请求方法、路径与载荷解码后转交本模块处理（完整 Spin 工程见第 5.3 节）。

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HttpRequest {
    pub method: String,
    pub path: String,
    pub body: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HttpResponse {
    pub status: u16,
    pub content_type: &'static str,
    pub body: Vec<u8>,
}

/// 处理单次无状态 HTTP 请求
pub fn handle_request(req: &HttpRequest) -> HttpResponse {
    match (req.method.as_str(), req.path.as_str()) {
        ("GET", "/healthz") => HttpResponse {
            status: 200,
            content_type: "application/json",
            body: br#"{"status":"ok","runtime":"wasm"}"#.to_vec(),
        },
        ("POST", "/echo") => HttpResponse {
            status: 200,
            content_type: "application/octet-stream",
            body: req.body.clone(),
        },
        _ => HttpResponse {
            status: 404,
            content_type: "application/json",
            body: br#"{"error":"not_found"}"#.to_vec(),
        },
    }
}

/// 导出供轻量宿主测算实例初始化开销的 C ABI 探针函数
#[no_mangle]
pub extern "C" fn health_status_code() -> i32 {
    let req = HttpRequest {
        method: "GET".to_string(),
        path: "/healthz".to_string(),
        body: Vec::new(),
    };
    i32::from(handle_request(&req).status)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn health_endpoint_returns_ok() {
        let req = HttpRequest {
            method: "GET".into(),
            path: "/healthz".into(),
            body: vec![],
        };
        let resp = handle_request(&req);
        assert_eq!(resp.status, 200);
        assert_eq!(resp.content_type, "application/json");
    }

    #[test]
    fn echo_endpoint_preserves_payload() {
        let req = HttpRequest {
            method: "POST".into(),
            path: "/echo".into(),
            body: b"hello-wasm".to_vec(),
        };
        let resp = handle_request(&req);
        assert_eq!(resp.status, 200);
        assert_eq!(resp.body, b"hello-wasm");
    }

    #[test]
    fn unknown_route_returns_404() {
        let req = HttpRequest {
            method: "GET".into(),
            path: "/missing".into(),
            body: vec![],
        };
        assert_eq!(handle_request(&req).status, 404);
    }
}
