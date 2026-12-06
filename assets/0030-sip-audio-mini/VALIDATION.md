# 0030 独立小程序（最小 SIP 音频媒体端）：脱敏验证摘要

验证日期 2026-12-06，所有时刻为 Asia/Tokyo（JST）。上游固定 `f1b59bf6e85fa529dc0c8ed94a91e17a00cd8afa`。本轮未改库、依赖或官方示例/测试，也没有给上游开 PR。此文件是参考实现实际运行的字段摘录，不是用户本机结果，不是官方示例 stdout，也不是真实话机、浏览器或 Windows 成功记录。完整未脱敏 SDP 只留在非公开验证目录，不在本文件中出现。地址、端口、SSRC 已替换。本轮主路径是纯 RTP（`Keying::None`），没有 `a=crypto`。

## 环境和命令

- 通过运行发生在 Linux 教学电脑：Debian GNU/Linux 13（trixie），kernel 6.12.113+。不是用户的 Windows。
- rustc 1.100.0 (0ef1bc386 2026-11-09)，cargo 1.100.0 (3acc79c0c 2026-11-05)，显式使用 `+1.100.0`。此提交 `edition = "2024"`。
- 在参考 crate（独立 crate，以 path 依赖该固定提交工作树；不是上游仓库内的 `examples/`）执行：
  - `cargo +1.100.0 build`
  - 两个进程：`cargo +1.100.0 run -- --role answer --dir <exchange>` 与 `cargo +1.100.0 run -- --role offer --dir <exchange>`
  - 最终证据亦用已编译二进制直接跑两端，墙钟约 2.87 秒
- 已发布练习目录里的 `Cargo.toml` 使用同一固定提交的 git rev。本轮没有再跑一遍 git 依赖编译。
- 编译保留原库三条 `fetch_update` 弃用警告，不是本课改了依赖。
- 运行后用于对照的只读工作树 HEAD 仍是上述固定提交。共享上游克隆保持在 e13b5f2，未检出、未拉取、未改脏。

## 参考实现本轮结果（2026-12-06）

配置从 `RtcConfiguration::sip()` 起步，保持 `Connectivity::Sdp` 与 `Keying::None`。本轮实际加上的字段是：

- `bind_ips = [127.0.0.1]`
- `media_capabilities` 限定为 `AudioCapability::pcmu()`
- 双方用 `RtpSender::builder` 传入显式非 0 SSRC（offer 3001 / answer 3002，教学用）

两个进程（`--role offer` / `--role answer`），SDP 经 `offer.sdp` / `answer.sdp` 文件交换，不是话机。

14:39:00.514–14:39:34.811 JST，`cargo +1.100.0 build` 退出码 0，`Finished dev profile` 约 34.12 秒（path 依赖该固定提交工作树，含依赖下载与库编译）。stderr 仍出现原库三条 `fetch_update` 弃用警告。

14:40:40.220–14:40:43.093 JST，已编译二进制两端同时运行，两端退出码均为 0，墙钟约 2.871 秒。stdout（已脱敏）含：

- 本地 offer / answer：`RTP/AVP`、`a=sendrecv`、`a=rtpmap:0 PCMU/8000`；无 crypto / fingerprint / ICE
- `role=offer peer=Connected` 与 `role=answer peer=Connected`
- 两端均打印 `first_audio_sample=MediaSample::Audio bytes=160 clock_rate=8000`（`rtp_timestamp` 各次运行会变）
- `PASS: offer role negotiated + MediaSample::Audio`
- `PASS: answer role negotiated + MediaSample::Audio`

不能证明已经接过真实 SIP INVITE、真实话机、浏览器、公网或 SDES 主路径。收包后参考实现会继续泵送约 2 秒，避免一端先收后停泵导致对端饿死；这是教学参考细节，不是库 API 要求。

## 与第25 / 第26课的边界

- 第25课：同进程、`sip()` 纯 RTP 回环
- 第26课：同进程、`sip()` + `Keying::Sdes`，SDP 字符串边界
- 本课：双进程、`sip()` 纯 RTP，SDP **文件**交换。不是把第26课再讲一遍。
