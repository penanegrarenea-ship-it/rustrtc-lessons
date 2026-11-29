# 0026 参考实现：脱敏 SDP 摘录

来源：第26课参考实现（同进程 `sip()` + `Keying::Sdes` 音频，SDP 字符串交接），不是官方示例，也不是一次电话或浏览器通话。运行于 2026-11-29 12:54:33 JST，Asia/Tokyo，Linux 教学电脑，退出码 0。上游固定 `f1b59bf6e85fa529dc0c8ed94a91e17a00cd8afa`。地址、端口、会话标识、SSRC（含 `cname:rustrtc-cname-…` 中的数值）和 `a=crypto` 的 inline 密钥已替换。完整未脱敏文本只留在非公开验证目录。

配置从 `RtcConfiguration::sip()` 起步，再只改 `keying = Keying::Sdes`（`Connectivity::Sdp` 不变），另加 `bind_ips = 127.0.0.1`、媒体能力限定为 PCMU，以及发送时的显式非 0 SSRC。随后双方 Connected，并且两个方向都收到 `MediaSample::Audio`（各 160 字节，clock_rate 8000）。

## Offer（脱敏）

```sdp
v=0
o=- [sess] [vers] IN IP4 [addr]
s=-
c=IN IP4 [addr]
t=0 0
m=audio [port] RTP/SAVP 0
a=sendrecv
a=rtpmap:0 PCMU/8000
a=rtcp-mux
a=rtcp:[rtcp-port]
a=ssrc:[ssrc] cname:rustrtc-cname-[ssrc]
a=crypto:1 AES_CM_128_HMAC_SHA1_80 inline:<redacted>|2^31
```

字段核对：`m_protocols=["RTP/SAVP"]`；`has_a=crypto=true`；`has_a=fingerprint=false`；`has_a=ice-ufrag=false`；`has_a=ice-pwd=false`；`has_a=ice-lite=false`；`has_a=candidate=false`；`has_a=setup=false`。

## Answer（脱敏）

```sdp
v=0
o=- [sess] [vers] IN IP4 [addr]
s=-
c=IN IP4 [addr]
t=0 0
m=audio [port] RTP/SAVP 0
a=sendrecv
a=rtpmap:0 PCMU/8000
a=rtcp-mux
a=ssrc:[ssrc] cname:rustrtc-cname-[ssrc]
a=crypto:1 AES_CM_128_HMAC_SHA1_80 inline:<redacted>|2^31
```

字段核对与 offer 相同。本轮 answer 没有单独的 `a=rtcp:` 行。

阅读要点：协议是 `RTP/SAVP`，编码是 PCMU PT 0，有媒体级 `a=crypto`，没有 `a=fingerprint`，没有 ICE 属性。这是 `sip()` 加上 `Keying::Sdes` 的协商证据。inline 密钥已替换为可见占位符 `inline:<redacted>`。打印这些字段之后，还必须两个方向都等到 `MediaSample::Audio` 才算跑通。
