# 0028 SIP 媒体重协商（Hold / Resume）：脱敏验证摘要

验证日期 2026-12-06，所有时刻为 Asia/Tokyo（JST）。上游固定 `f1b59bf6e85fa529dc0c8ed94a91e17a00cd8afa`。本轮未改库、依赖或官方示例/测试，也没有给上游开 PR。此文件是参考实现与官方测试实际运行的字段摘录，不是用户本机结果，不是官方示例 stdout，也不是真实话机、浏览器或 Windows 成功记录。完整未脱敏 SDP 只留在非公开验证目录，不在本文件中出现。地址、端口、SSRC 已替换。本轮主路径是纯 RTP（`Keying::None`），没有 `a=crypto`。

## 环境和命令

- 通过运行发生在 Linux 教学电脑：Debian GNU/Linux 13（trixie），kernel 6.12.113+。不是用户的 Windows。
- rustc 1.100.0 (0ef1bc386 2026-11-09)，cargo 1.100.0 (3acc79c0c 2026-11-05)，显式使用 `+1.100.0`。此提交 `edition = "2024"`。
- 在参考 crate（独立 crate，以 path 依赖该固定提交工作树；不是上游仓库内的 `examples/`）执行：
  - `cargo +1.100.0 build`
  - `cargo +1.100.0 run`
- 已发布练习目录里的 `Cargo.toml` 使用同一固定提交的 git rev。本轮没有再跑一遍 git 依赖编译。
- 编译保留原库三条 `fetch_update` 弃用警告，不是本课改了依赖。
- 运行后用于对照的只读工作树 HEAD 仍是上述固定提交。共享上游克隆保持在 e13b5f2，未检出、未拉取、未改脏。

## 参考实现本轮结果（2026-12-06）

配置从 `RtcConfiguration::sip()` 起步，保持 `Connectivity::Sdp` 与 `Keying::None`。本轮实际加上的字段是：

- `bind_ips = [127.0.0.1]`
- `media_capabilities` 限定为 `AudioCapability::pcmu()`
- 双方用 `RtpSender::builder` 传入显式非 0 SSRC

两个 in-process `PeerConnection`（holder / held），不是话机。三相均为 SDP 字符串交接。

05:09:55.721–05:09:57.519 JST，`cargo +1.100.0 build` 退出码 0，`Finished dev profile` 约 1.76 秒（库与依赖已在先前编译过）。stderr 仍出现原库三条 `fetch_update` 弃用警告。

05:10:08.554–05:10:13.485 JST，`cargo +1.100.0 run` 退出码 0，`Finished` 约 0.09 秒，墙钟约 4.93 秒。stdout（已脱敏）含：

- 初协商：双方 `RTP/AVP`、`a=sendrecv`、`a=rtpmap:0 PCMU/8000`；无 crypto / fingerprint / ICE
- `both_peers=Connected`
- phase1：双向 `MediaSample::Audio`；`holder_packets` 与 `held_packets` 均上升（示例计数 76/76）
- Hold：offer `a=sendonly`，answer `a=recvonly`；双方 Stable；同侧 `m=` 端口复用；`held_packets` 冻结（76→76）；holder 仍可 sendonly 发送；held 仍能收到
- Resume：双方 `a=sendrecv`；Stable；端口复用；held egress 恢复；双向 `MediaSample::Audio` 再启
- 最后一行：`PASS: phase1 media + phase2 held-egress-stop + phase3 resume`

本轮 `sip()` 直连 SDP 未序列化 `a=mid`（`mid_attrs=[]`）。这是该配置下的实际结果，不是故障。`holder_quiet_window=false` 表示 Hold 后 holder 侧仍可能短暂收到在途包；硬闸门是 held 的 `packets_sent` 冻结。

不能证明已经接过真实 SIP re-INVITE、真实话机、公网或 Sdes 重密钥。

## 官方旁证（须标明测的是哪一条路径）

同一天 05:07:48.267–05:08:09.159 JST，在固定提交工作树执行：

`cargo +1.100.0 test --test direction_lifecycle_test --test negotiated_send_direction_test --test negotiated_send_direction_egress_test --test sdp_session_direction_test -- --nocapture`

退出码 0。结果：direction_lifecycle 6 passed；negotiated_send_direction_egress 7 passed；negotiated_send_direction 10 passed；sdp_session_direction 7 passed。保留三条 `fetch_update` 弃用警告。

05:08:14.451–05:08:16.357 JST，`cargo +1.100.0 test --test rtp_reinvite_comprehensive_test -- --nocapture`，退出码 0，25 passed（含 `test_direction_change_hold` / `unhold` 等）。该套件用 `RtcConfiguration::sip()`，覆盖方向等 reinvite 语义，但仍不是本课「三相媒体启停」参考程序本身。

必须标明：`tests/ice_hold_renegotiation.rs` 是 ICE + DataChannel 回归，不是本课音频路径；`examples/rtp_reinvite_demo.rs` 走 `webrtc()` 且主题是 PT/extmap，demo 不真正发 RTP——不要当作本课 Hold 判据。

## 未测范围

Windows、真实话机、浏览器、公网 NAT、Sdes 重密钥、ICE Hold、对端发起 Hold / `inactive` 变体，均未在本轮作为及格路径验收。已发布的 git 依赖 `Cargo.toml` 未在本轮重新编译运行。不要把覆盖写成掌握。不要把本课参考实现写成官方示例。
