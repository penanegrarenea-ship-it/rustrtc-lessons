# 0034 RTCP SDES CNAME · 两块钟 · BYE（参考实现）

学习用参考，不是官方示例，也不是你已经独立写完的程序。

## 做什么

同进程两条 `sip()` PeerConnection，PCMU：

1. 配置显式 CNAME（`lesson34-alice` / `lesson34-bob`），打印脱敏 SDP 中的 `a=ssrc:[redacted] cname:...`
2. 经 `RtpSender::subscribe_rtcp` 观察 SR 的 NTP / RTP 时间戳字段
3. 探测 SDES / BYE 是否经 `subscribe_rtcp` 交付（本钉过滤，预期看不到）
4. `close` 后记录 BYE 探测结果；本课不抓网线包

## 本机（Windows 11 PowerShell）

公开 `Cargo.toml` 使用 git rev。需要 rustc/cargo **1.100.0**：

```powershell
cargo +1.100.0 build
cargo +1.100.0 run
```

## Linux 教学箱

证据用 path 依赖钉住工作树；见 `assets/0034-rtcp-sdes-clocks-bye/VALIDATION.md`。

未测浏览器 / Windows / 话机 / 公网。
