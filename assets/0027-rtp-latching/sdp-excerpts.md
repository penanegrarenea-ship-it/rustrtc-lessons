# 0027 参考实现：脱敏 SDP 摘录

来源：第27课参考实现（同进程 `sip()` + `enable_latching` 音频，offer 端口与真实发送端口错位），不是官方示例，也不是一次电话或浏览器通话。运行于 2026-12-02 08:35:09 JST，Asia/Tokyo，Linux 教学电脑，退出码 0。上游固定 `f1b59bf6e85fa529dc0c8ed94a91e17a00cd8afa`。地址、端口、会话标识和 SSRC（含 `cname:rustrtc-cname-…` 中的数值，以及占位对端的 `cname`）已替换。完整未脱敏文本只留在非公开验证目录。

配置从 `RtcConfiguration::sip()` 起步，再只改 `enable_latching`（`Connectivity::Sdp`、`Keying::None` 不变），另加 `bind_ips = 127.0.0.1`、媒体能力限定为 PCMU，以及显式非 0 SSRC。offer 由程序构造，`m=` 指向占位（decoy）端口；随后同进程 UDP 套接字从另一个端口发送 PCMU PT 0。两次实验的 offer/answer 字段形状相同，如下。

## Offer（脱敏）

```sdp
v=0
o=- [sess] [vers] IN IP4 [addr]
s=-
c=IN IP4 [addr]
t=0 0
m=audio [port] RTP/AVP 0
a=rtpmap:0 PCMU/8000
a=sendrecv
a=rtcp-mux
a=ssrc:[ssrc] cname:[cname]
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

字段核对与 offer 相同。

阅读要点：协议是 `RTP/AVP`，编码是 PCMU PT 0，没有 `a=crypto`，没有 `a=fingerprint`，没有 ICE 属性。这是 `sip()` 保持 `Keying::None` 的协商证据。打印这些字段之后，还必须看回程 RTP 落到了哪一个端口：`enable_latching = true` 时，真实源端口收到回程，且引擎收到 `MediaSample::Audio`（160 字节，clock_rate 8000）；`enable_latching = false` 时，回程仍到达 SDP 里的原端口，真实源端口短超时收不到。只核对 SDP 或只等到 Connected，都不算跑通。


## 教学 SDP 数字（课后补充）

第3节教学示例里的端口 `40001`/`40002`/`50001` 与 SSRC `1111`/`2222` 是示意值，不是上方脱敏摘录所对应的实验室端口。脱敏摘录仍代表 2026-12-02 参考运行的字段形状。
