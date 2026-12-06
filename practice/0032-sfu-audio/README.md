# 0032 SFU 仅音频转发 — 参考实现

学习用参考，不是你已经写出的作业，也不是官方 `rustrtc_sfu` 示例。

## 本课在证明什么

- 主路径：`RtcConfiguration::webrtc()`（ICE × DTLS，`webrtc_extensions=true`）
- 用官方 SFU 同款思路：`sample_track` + `MediaRelay::with_capacity` + 转发环 + `add_track_with_stream_id`
- 发布端泵 PCMU；两个订阅端各自收到 `MediaSample::Audio`
- **不是**混音（MCU）；**不是**浏览器页；**不是** `sip()` 配方

## 诚实边界

- 官方 `examples/rustrtc_sfu.rs` + `examples/static/sfu.html` 是多用户**视频会议**演示（`getUserMedia({video:true,audio:true})`，视频网格，PLI）
- 本参考改成只发音频、无 HTTP、无浏览器
- `sip()` 默认 `webrtc_extensions=false`，不是本钉 SFU 示例路径

## Linux 教学电脑（已跑通的证据环境）

```powershell
# PowerShell 写法（在练习目录）
cargo +1.100.0 build
cargo +1.100.0 run
```

Linux 教学箱实际验证用 path 依赖固定提交工作树；本目录 `Cargo.toml` 写的是 git rev。本轮发布前执行器未再编一遍 git 依赖。

## 通过标准

1. 发布腿 Connected  
2. 两条订阅腿 Connected  
3. 两个订阅端各自 ≥10 个 `MediaSample::Audio`  
4. 对照：`sip()` 的 `webrtc_extensions=false`  

不要声称 Windows / 浏览器 / 公网 / 话机成功。
