# 0032 脱敏 SDP 摘录（sfu_out_a local）

来源：Linux 教学电脑 path 依赖运行日志（2026-12-06 JST）。完整未脱敏 SDP 仅留在私有验证目录，不进公开仓/zip。

```
m=audio [port] UDP/TLS/RTP/SAVPF 0
a=ice-ufrag:[redacted]
a=ice-pwd:[redacted]
a=fingerprint:sha-256 [redacted]
a=candidate:[redacted]
a=mid:0
a=sendrecv
a=rtpmap:0 PCMU/8000
a=rtcp-mux
a=rtcp-mux-only
```

说明：`UDP/TLS/RTP/SAVPF` 表明 webrtc()/DTLS 路径；载荷为 PCMU（PT 0）。若出现 `a=crypto:`，公开材料写 `inline:\<redacted>`（HTML：`inline:&lt;redacted&gt;`）。本课主路径是 DTLS，无 SDES crypto 行。
