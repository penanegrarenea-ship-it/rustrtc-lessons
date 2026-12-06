# 0031 GCC 带宽估计（仅音频）：脱敏验证摘要

验证日期 2026-12-06，所有时刻为 Asia/Tokyo（JST）。上游固定 `f1b59bf6e85fa529dc0c8ed94a91e17a00cd8afa`。本轮未改库、依赖或官方示例/测试，也没有给上游开 PR。此文件是参考实现实际运行的字段摘录，不是用户本机结果，不是官方示例 stdout，也不是真实话机、浏览器或 Windows 成功记录。完整未脱敏 SDP 只留在非公开验证目录，不在本文件中出现。地址、端口、ICE 凭证、指纹、SSRC 已替换。

## 环境和命令

- 通过运行发生在 Linux 教学电脑：Debian GNU/Linux 13（trixie）。不是用户的 Windows。
- rustc 1.100.0，cargo 1.100.0，显式 `+1.100.0`。此提交 `edition = "2024"`。
- 验证 crate：`/workspace/rustrtc-0031-gcc-bandwidth-validation`（path 依赖固定提交工作树 `/workspace/rustrtc-0020-audio-saver` @ f1b59bf）。
- 发布用练习目录 `Cargo.toml` 使用同一固定提交的 **git rev**。本轮**没有**再跑一遍 git 依赖编译。
- 共享上游克隆 `/workspace/rustrtc` 保持在 e13b5f2，未检出到 pin、未改脏。
- 教学细节：out-of-tree 创建解析到 rcgen 0.14.11 时，`PeerConnection::new(webrtc())` 曾恐慌（PKCS#8 / OID 1.2.840.10045.3.1.7）。钉 `rcgen = "=0.14.10"` 后恢复。官方 in-tree `tests/gcc_twcc.rs` 不受影响（其 Cargo.lock 含 0.14.10）。这不是库 API 要求。

## 参考实现本轮结果

配置：`RtcConfiguration::webrtc()`，`enable_gcc=true`，`media_capabilities` 仅 PCMU，且 `rtcp_fbs=["nack"]`（否则估计器不挂上，`target_bitrate=None`）。

- 16:30:34–16:30:36 JST：`cargo +1.100.0 build` 退出 0（rcgen 钉妥后）。
- 16:35:37.660–16:35:37.931 JST：`./target/debug/gcc-bandwidth-audio` 退出 0。
- 双方 Connected；协商到 transport-cc extmap；`a=rtcp-fb:0 nack`。
- `initial target_bitrate=Some(1000000)`；`GCC-AUDIO-OK target_bitrate=722500`。
- 对照：`sip()+enable_gcc` offer 无 `transport-wide-cc`。
- 同日官方 `cargo +1.100.0 test --test gcc_twcc -- --exact gcc_loop_runs_over_loopback` 退出 0（VP8 对照，非本课主路径）。

不能证明浏览器、公网 NAT、真实 SIP、或 Windows 成功。PCMU 载荷仍为 CBR；库未限速。

## 音频诚实边界（再次）

- 官方 e2e GCC 测是视频；音频课证明同一 TWCC→估计环在仅音频 m= 上可观测。
- 估计常量是视频尺度；PCMU 不会因估计变大/变小而改 64 kbps 载荷。
- `sip()` 默认无 WebRTC 扩展，不是本课 GCC 观测主路径。
