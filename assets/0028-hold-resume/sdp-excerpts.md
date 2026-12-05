# 0028 脱敏 SDP 摘录

来源：Linux 教学电脑上第28课参考实现的一次成功运行（2026-12-06，Asia/Tokyo）。不是官方示例，不是一次电话。地址、端口、SSRC 已替换为占位符。主路径 `Keying::None`，无 `a=crypto`。

教学叙述里的端口只作示意（例如「holder 侧端口」「held 侧端口」），不要把真实实验端口写进公开材料。

## initial offer

```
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

## initial answer

```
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

## hold offer

```
v=0
o=- [sess] [vers] IN IP4 [addr]
s=-
c=IN IP4 [addr]
t=0 0
m=audio [port] RTP/AVP 0
a=sendonly
a=rtpmap:0 PCMU/8000
a=rtcp-mux
a=ssrc:[ssrc] cname:rustrtc-cname-[ssrc]
```

## hold answer

```
v=0
o=- [sess] [vers] IN IP4 [addr]
s=-
c=IN IP4 [addr]
t=0 0
m=audio [port] RTP/AVP 0
a=recvonly
a=rtpmap:0 PCMU/8000
a=rtcp-mux
```

## resume offer

```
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

## resume answer

```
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
