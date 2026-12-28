use anyhow::Result;
use serde::{Deserialize, Serialize};
use spin_sdk::http::{IntoResponse, Method, Request, Response};
use spin_sdk::http_component;
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Serialize)]
struct HealthResp {
    status: &'static str,
    runtime: &'static str,
}

#[derive(Deserialize)]
struct CreateOrderReq {
    sku: String,
    qty: u32,
}

#[derive(Serialize)]
struct OrderResp {
    order_id: String,
    sku: String,
    qty: u32,
    trace_id: String,
}

#[derive(Serialize)]
struct StructuredLog<'a> {
    ts_ms: u128,
    level: &'a str,
    trace_id: &'a str,
    method: &'a str,
    path: &'a str,
    msg: &'a str,
}

fn extract_trace_id(req: &Request) -> String {
    req.header("traceparent")
        .or_else(|| req.header("x-request-id"))
        .and_then(|v| v.as_str())
        .map(str::to_owned)
        .unwrap_or_else(|| "trace-local".to_owned())
}

fn emit_log(level: &str, trace_id: &str, req: &Request, msg: &str) {
    let ts_ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);
    let rec = StructuredLog {
        ts_ms,
        level,
        trace_id,
        method: &req.method().to_string(),
        path: req.path(),
        msg,
    };
    if let Ok(line) = serde_json::to_string(&rec) {
        println!("{line}");
    }
}

#[http_component]
fn handle_request(req: Request) -> Result<impl IntoResponse> {
    let trace_id = extract_trace_id(&req);
    match (req.method(), req.path()) {
        (&Method::Get, "/health") => {
            let body = serde_json::to_vec(&HealthResp {
                status: "ok",
                runtime: "spin-wasm",
            })?;
            Ok(Response::builder()
                .status(200)
                .header("content-type", "application/json")
                .header("x-request-id", &trace_id)
                .body(body)
                .build())
        }
        (&Method::Post, "/api/v1/orders") => {
            let payload = match serde_json::from_slice::<CreateOrderReq>(req.body()) {
                Ok(v) if !v.sku.trim().is_empty() && v.qty > 0 => v,
                _ => {
                    emit_log("WARN", &trace_id, &req, "invalid order payload");
                    return Ok(Response::builder()
                        .status(400)
                        .header("content-type", "application/json")
                        .body(br#"{"error":"invalid sku or qty"}"#.to_vec())
                        .build());
                }
            };
            emit_log("INFO", &trace_id, &req, "order accepted");
            let resp = OrderResp {
                order_id: format!("ord-{}-{}", payload.sku, payload.qty),
                sku: payload.sku,
                qty: payload.qty,
                trace_id: trace_id.clone(),
            };
            Ok(Response::builder()
                .status(201)
                .header("content-type", "application/json")
                .header("x-request-id", &trace_id)
                .body(serde_json::to_vec(&resp)?)
                .build())
        }
        _ => Ok(Response::builder()
            .status(404)
            .header("content-type", "application/json")
            .body(br#"{"error":"route not found"}"#.to_vec())
            .build()),
    }
}
