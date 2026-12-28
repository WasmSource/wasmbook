package main

import (
	"fmt"
	"strings"
	"time"

	"github.com/tetratelabs/proxy-wasm-go-sdk/proxywasm"
	"github.com/tetratelabs/proxy-wasm-go-sdk/proxywasm/types"
	"github.com/tidwall/gjson"
)

func main() {
	proxywasm.SetVMContext(&vmContext{})
}

type vmContext struct {
	types.DefaultVMContext
}

func (*vmContext) NewPluginContext(contextID uint32) types.PluginContext {
	return &pluginContext{
		whitelist: make(map[string]string),
	}
}

type pluginContext struct {
	types.DefaultPluginContext
	whitelist        map[string]string
	metricAuthorized proxywasm.MetricCounter
	metricRejected   proxywasm.MetricCounter
	metricLatencyUs  proxywasm.MetricHistogram
}

func (p *pluginContext) OnPluginStart(configSize int) types.OnPluginStartStatus {
	p.metricAuthorized = proxywasm.DefineCounterMetric("wasm_api_key_auth_authorized_total")
	p.metricRejected = proxywasm.DefineCounterMetric("wasm_api_key_auth_rejected_total")
	p.metricLatencyUs = proxywasm.DefineHistogramMetric("wasm_api_key_auth_latency_us")

	raw, err := proxywasm.GetPluginConfiguration()
	if err != nil || len(raw) == 0 {
		logJSON("error", "missing plugin configuration")
		return types.OnPluginStartStatusFailed
	}

	parsed := gjson.GetBytes(raw, "api_keys")
	if !parsed.IsArray() {
		logJSON("error", "api_keys array required in configuration")
		return types.OnPluginStartStatusFailed
	}

	next := make(map[string]string)
	parsed.ForEach(func(_, item gjson.Result) bool {
		k := strings.TrimSpace(item.Get("key").String())
		t := strings.TrimSpace(item.Get("tenant").String())
		if k != "" && t != "" {
			next[k] = t
		}
		return true
	})
	if len(next) == 0 {
		logJSON("error", "empty api_keys whitelist rejected")
		return types.OnPluginStartStatusFailed
	}
	p.whitelist = next
	logJSON("info", "plugin initialized", "tenants", fmt.Sprintf("%d", len(next)))
	return types.OnPluginStartStatusOK
}

func (p *pluginContext) NewHttpContext(contextID uint32) types.HttpContext {
	return &httpContext{contextID: contextID, plugin: p}
}

type httpContext struct {
	types.DefaultHttpContext
	contextID uint32
	plugin    *pluginContext
}

func (ctx *httpContext) OnHttpRequestHeaders(numHeaders int, endOfStream bool) types.Action {
	start := time.Now()
	defer func() {
		ctx.plugin.metricLatencyUs.Record(uint64(time.Since(start).Microseconds()))
	}()

	path, _ := proxywasm.GetHttpRequestHeader(":path")
	if path == "/healthz" || path == "/readyz" {
		return types.ActionContinue
	}

	apiKey, err := proxywasm.GetHttpRequestHeader("x-api-key")
	if err != nil || strings.TrimSpace(apiKey) == "" {
		ctx.plugin.metricRejected.Increment(1)
		ctx.rejectUnauthorized("missing x-api-key header")
		return types.ActionPause
	}

	tenant, ok := ctx.plugin.whitelist[apiKey]
	if !ok {
		ctx.plugin.metricRejected.Increment(1)
		ctx.rejectUnauthorized("invalid api key")
		return types.ActionPause
	}

	ctx.plugin.metricAuthorized.Increment(1)
	// 防身份伪造关键防线：使用 ReplaceHttpRequestHeader 强制覆盖客户端可能伪造的同名头
	_ = proxywasm.ReplaceHttpRequestHeader("x-tenant-id", tenant)
	_ = proxywasm.RemoveHttpRequestHeader("x-api-key")
	return types.ActionContinue
}

func (ctx *httpContext) rejectUnauthorized(reason string) {
	reqID, _ := proxywasm.GetHttpRequestHeader("x-request-id")
	traceParent, _ := proxywasm.GetHttpRequestHeader("traceparent")
	logJSON("warn", "request unauthorized", "reason", reason, "request_id", reqID, "traceparent", traceParent)

	body := fmt.Sprintf(`{"error":"unauthorized","reason":%q}`, reason)
	headers := [][2]string{
		{"content-type", "application/json"},
		{"www-authenticate", `ApiKey realm="gateway"`},
	}
	if reqID != "" {
		headers = append(headers, [2]string{"x-request-id", reqID})
	}
	_ = proxywasm.SendHttpResponse(401, headers, []byte(body), -1)
}

func buildCalloutTraceHeaders(baseHeaders [][2]string) [][2]string {
	for _, key := range []string{"traceparent", "tracestate", "x-request-id"} {
		if val, err := proxywasm.GetHttpRequestHeader(key); err == nil && val != "" {
			baseHeaders = append(baseHeaders, [2]string{key, val})
		}
	}
	return baseHeaders
}

func logJSON(level string, msg string, kv ...string) {
	var sb strings.Builder
	sb.Grow(160)
	fmt.Fprintf(&sb, `{"level":%q,"plugin":"api_key_auth","msg":%q`, level, msg)
	for i := 0; i+1 < len(kv); i += 2 {
		fmt.Fprintf(&sb, `,%q:%q`, kv[i], kv[i+1])
	}
	sb.WriteByte('}')
	switch level {
	case "error":
		proxywasm.LogError(sb.String())
	case "warn":
		proxywasm.LogWarn(sb.String())
	default:
		proxywasm.LogInfo(sb.String())
	}
}
