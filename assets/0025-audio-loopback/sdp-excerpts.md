# 0025 参考实现：脱敏 SDP 摘录

来源：第25课参考实现（同进程 `sip()` 音频回环），不是官方示例，也不是一次电话或浏览器通话。运行于 2026-11-29 11:15:53 JST，Asia/Tokyo，Linux 教学电脑，退出码 0。上游固定 `f1b59bf6e85fa529dc0c8ed94a91e17a00cd8afa`。地址、端口、会话标识和 SSRC（含 `cname:rustrtc-cname-…` 中的数值）已替换。完整未脱敏文本只留在非公开验证目录。

配置从 `RtcConfiguration::sip()` 起步（`Connectivity::Sdp` × `Keying::None`），另加 `bind_ips = 127.0.0.1`、媒体能力限定为 PCMU，以及发送时的显式非 0 SSRC。随后双方 Connected，并收到 `MediaSample::Audio`（160 字节，clock_rate 8000）。

## Offer（脱敏）

```sdp
v=0
o=- [sess] [vers] IN IP4 [addr]
s=-
c=IN IP4 [addr]
t=0 0
m=audio [port] RTP/AVP 0
a=sendrecv
a=rtpmap:0 PCMU/8000
a=rtcp-mux
a=rtcp:[rtcp-port]
a=ssrc:[ssrc] cname:rustrtc-cname-[ssrc]
```

字段核对：`m_protocols=["RTP/AVP"]`；`has_a=crypto=false`；`has_a=fingerprint=false`；`has_a=ice-ufrag=false`；`has_a=ice-pwd=false`；`has_a=ice-lite=false`；`has_a=candidate=false`；`has_a=setup=false`。

## Answer（脱敏）

```sdp
v=0
o=- [sess] [vers] IN IP4 [addr]
s=-
c=IN IP4 [addr]
t=0 0
m=audio [port] RTP/AVP 0
a=sendrecv
a=rtpmap:0 PCMU/8000
a=rtcp-mux
a=ssrc:[ssrc] cname:rustrtc-cname-[ssrc]
```

字段核对与 offer 相同。本轮 answer 没有单独的 `a=rtcp:` 行。

阅读要点：协议是 `RTP/AVP`，编码是 PCMU PT 0，没有 `a=crypto`，没有 `a=fingerprint`，没有 ICE 属性。这是 `sip()` 纯 RTP 路径的协商证据。打印这些字段之后，还必须等到 `MediaSample::Audio` 到达才算跑通。
