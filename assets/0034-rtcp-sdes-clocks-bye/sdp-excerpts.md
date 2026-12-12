# 0034 脱敏 SDP 摘录（Linux 教学箱实跑）

时区 Asia/Tokyo。端口与 SSRC 已替换。CNAME 为实验配置的稳定名，可公开。

## offerer 本地 offer（sip Negotiate）

```
c=IN IP4 [redacted]
m=audio [port] RTP/AVP 0
a=sendrecv
a=rtpmap:0 PCMU/8000
a=rtcp-mux
a=rtcp:[port]
a=ssrc:[redacted] cname:lesson34-alice
```

要点：`a=ssrc` 行同时带 `cname:`。第33课公开摘录把整行写成 `a=ssrc:[redacted]`，**脱敏了整行**，不等于当时没有 cname。

## answerer 本地 answer

```
c=IN IP4 [redacted]
m=audio [port] RTP/AVP 0
a=mid:0
a=sendrecv
a=rtpmap:0 PCMU/8000
a=rtcp-mux
a=ssrc:[redacted] cname:lesson34-bob
```

若材料出现 SDES crypto，占位写 `inline:\<redacted>`（Markdown）或 `inline:&lt;redacted&gt;`（HTML）。
