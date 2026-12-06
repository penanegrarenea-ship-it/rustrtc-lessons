# 0032 SFU 仅音频转发 — VALIDATION（Linux 教学电脑）

时区：Asia/Tokyo（JST）。固定提交：`f1b59bf6e85fa529dc0c8ed94a91e17a00cd8afa`。  
验证目录：`/workspace/rustrtc-0032-sfu-audio-validation`（path 依赖 pin 工作树）。  
共享克隆 `/workspace/rustrtc` 保持 `e13b5f2` 未动。pin 工作树只读。

## 命令（Linux 教学箱已跑）

```bash
cd /workspace/rustrtc-0032-sfu-audio-validation
cargo +1.100.0 build   # 23:36:45.446–23:36:47.527 JST，退出 0
cargo +1.100.0 run     # 23:36:50.359–23:36:52.572 JST，退出 0
```

对照（库内 MediaRelay 扇出单元测）：

```bash
cd /workspace/rustrtc-0020-audio-saver
cargo +1.100.0 test --lib media::track::tests::relay_fan_out_delivers_samples -- --nocapture
# 约 23:37:29 JST，通过
```

教学细节：`rcgen = "=0.14.10"`（避免 out-of-tree webrtc()/DTLS 证书 PKCS#8 / OID 恐慌）。非库 API 要求。

## 结果摘要

- `sip_contrast webrtc_extensions=false`；`webrtc_path webrtc_extensions=true`
- `phase_relay_unit ok`（MediaRelay 双订阅各 160 字节 PCMU 样帧）
- `publisher_leg Connected`
- `sfu_in got remote track kind=Audio`
- `subscriber_a_leg Connected` / `subscriber_b_leg Connected`
- 脱敏 SDP：`m=audio … UDP/TLS/RTP/SAVPF 0`，`a=rtpmap:0 PCMU/8000`
- `forward_result sub_a_audio_frames=80 sub_b_audio_frames=80 sub_a_bytes=12800 sub_b_bytes=12800`
- `PASS audio-only SFU forward`

## 未证明

- 官方 `examples/static/sfu.html` 浏览器多标签
- Windows / 话机 / 公网 NAT
- git-dep 再编译
- 视频转发主路径（官方示例有视频；本课不跑）
- 用户已独立写出第30课小程序或第25–28课证据卡已验收（本课不声称）

## 与官方示例对照

| 项 | 官方 `rustrtc_sfu` | 本课参考 |
|---|---|---|
| 配置 | `RtcConfiguration::webrtc()` | 同 |
| 监听 | `127.0.0.1:8081` HTTP | 无 HTTP |
| 客户端 | 浏览器 `getUserMedia({video,audio})` | 同进程 PeerConnection |
| 转发 | `MediaRelay` 音+视频 | 仅 PCMU 音频 |
| 证据 | README 演示 | 双订阅端 `MediaSample::Audio` 计数 |
