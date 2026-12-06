# 0031 脱敏 SDP 摘录（音频 GCC）

来源：2026-12-06 JST Linux 教学电脑参考实现 stdout。已去掉地址、端口、ICE 凭证、指纹数值与 extmap 数字 id。

## Offer（局部）

```
m=audio [port] UDP/TLS/RTP/SAVPF 0
a=ice-ufrag:[redacted]
a=ice-pwd:[redacted]
a=fingerprint:sha-256 [redacted]
a=sendrecv
a=rtpmap:0 PCMU/8000
a=rtcp-fb:0 nack
a=extmap:[id] http://www.ietf.org/id/draft-holmer-rmcat-transport-wide-cc-extensions-01
a=rtcp-mux
a=rtcp-mux-only
```

## Answer（局部）

```
m=audio [port] UDP/TLS/RTP/SAVPF 0
a=ice-ufrag:[redacted]
a=ice-pwd:[redacted]
a=fingerprint:sha-256 [redacted]
a=rtpmap:0 PCMU/8000
a=rtcp-fb:0 nack
a=extmap:[id] http://www.ietf.org/id/draft-holmer-rmcat-transport-wide-cc-extensions-01
a=rtcp-mux
```

## 估计日志（脱敏）

```
both peers Connected
transport-cc negotiated extmap_id_present=true
initial target_bitrate=Some(1000000) (START=1000000)
GCC-AUDIO-OK target_bitrate=722500 bps
contrast sip()+enable_gcc=true webrtc_extensions=false transport-cc_in_offer=false
PASS: audio-only GCC observed estimate move + sip() contrast ok
```

若材料中出现 SDES，公开写法为 inline:\<redacted>（本课主路径无 a=crypto）。
