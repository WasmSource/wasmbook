package main

import (
	"testing"

	"github.com/stretchr/testify/require"
	"github.com/tetratelabs/proxy-wasm-go-sdk/proxywasm/proxytest"
	"github.com/tetratelabs/proxy-wasm-go-sdk/proxywasm/types"
)

const testConfig = `{
  "api_keys": [
    {"key": "key-tenant-a-prod-9f8e", "tenant": "tenant-a"}
  ]
}`

func TestApiKeyAuthFilter(t *testing.T) {
	opt := proxytest.NewEmulatorOption().
		WithVMContext(&vmContext{}).
		WithPluginConfiguration([]byte(testConfig))
	host, reset := proxytest.NewHostEmulator(opt)
	defer reset()

	require.Equal(t, types.OnPluginStartStatusOK, host.StartPlugin())

	// 1. Missing API key -> 401 Pause
	// proxy-wasm-go-sdk 把 PluginContextID 固定为 1，HTTP 流从 2 起。
	id1 := host.InitializeHttpContext()
	action1 := host.CallOnRequestHeaders(id1, [][2]string{
		{":path", "/api/orders"},
	}, false)
	require.Equal(t, types.ActionPause, action1)
	localResp := host.GetSentLocalResponse(id1)
	require.NotNil(t, localResp)
	require.Equal(t, uint32(401), localResp.StatusCode)

	// 2. Valid API key + spoofed X-Tenant-ID -> overwritten to tenant-a & key stripped
	ctxID := host.InitializeHttpContext()
	action2 := host.CallOnRequestHeaders(ctxID, [][2]string{
		{":path", "/api/orders"},
		{"x-api-key", "key-tenant-a-prod-9f8e"},
		{"x-tenant-id", "spoofed-admin"},
	}, false)
	require.Equal(t, types.ActionContinue, action2)
	hdrs := host.GetCurrentRequestHeaders(ctxID)
	headerMap := make(map[string]string)
	for _, kv := range hdrs {
		headerMap[kv[0]] = kv[1]
	}
	require.Equal(t, "tenant-a", headerMap["x-tenant-id"])
	_, hasSecret := headerMap["x-api-key"]
	require.False(t, hasSecret)
}
