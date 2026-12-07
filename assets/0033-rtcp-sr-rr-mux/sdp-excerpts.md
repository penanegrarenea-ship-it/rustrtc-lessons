# 0033 脱敏 SDP 摘录（Linux 教学箱实跑）

时区 Asia/Tokyo。端口与 SSRC 已替换。

## Case A — answer（offer 省略 a=rtcp-mux）

```
c=IN IP4 [redacted]
m=audio [port] RTP/AVP 0
a=sendrecv
a=rtpmap:0 PCMU/8000
a=rtcp:[port]
a=ssrc:[redacted]
```

要点：有 `a=rtcp:`，无 `a=rtcp-mux`。

## Case C — offerer 本地首 offer（sip Negotiate）

```
c=IN IP4 [redacted]
m=audio [port] RTP/AVP 0
a=sendrecv
a=rtpmap:0 PCMU/8000
a=rtcp-mux
a=rtcp:[port]
a=ssrc:[redacted]
```

要点：Negotiate 可同时广告 mux 并保留单独 RTCP 端口。

## Case C — answerer 本地 answer（offer 已含 mux）

```
c=IN IP4 [redacted]
m=audio [port] RTP/AVP 0
a=mid:0
a=sendrecv
a=rtpmap:0 PCMU/8000
a=rtcp-mux
a=ssrc:[redacted]
```

要点：应答跟随 offer 的 mux；此处无单独 `a=rtcp:`。

若材料出现 SDES crypto，占位写 `inline:\<redacted>`（Markdown）或 `inline:&lt;redacted&gt;`（HTML）。
