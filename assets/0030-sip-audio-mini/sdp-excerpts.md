# 0030 脱敏 SDP 摘录（教学占位）

以下数字与地址均为教学占位，不是 2026-12-06 实验室真实端口。主路径是 `RtcConfiguration::sip()`（`Connectivity::Sdp` × `Keying::None`），协议 `RTP/AVP`，无 `a=crypto` / fingerprint / ice-ufrag。

## offer.sdp（脱敏）

```
v=0
o=- <sess> <vers> IN IP4 <addr>
s=-
c=IN IP4 <addr>
t=0 0
m=audio <port> RTP/AVP 0
a=sendrecv
a=rtpmap:0 PCMU/8000
a=rtcp-mux
a=rtcp:<rtcp-port>
a=ssrc:<ssrc> cname:rustrtc-cname-<ssrc>
```

## answer.sdp（脱敏）

```
v=0
o=- <sess> <vers> IN IP4 <addr>
s=-
c=IN IP4 <addr>
t=0 0
m=audio <port> RTP/AVP 0
a=sendrecv
a=rtpmap:0 PCMU/8000
a=rtcp-mux
a=ssrc:<ssrc> cname:rustrtc-cname-<ssrc>
```

字段核对（两端本地 SDP）：

- `m=` 协议：`RTP/AVP`
- 方向：`a=sendrecv`
- `a=rtpmap:0 PCMU/8000`
- 无 `a=ice-ufrag` / `a=ice-pwd` / `a=ice-lite` / `a=candidate`
- 无 `a=crypto` / `a=fingerprint` / `a=setup`
