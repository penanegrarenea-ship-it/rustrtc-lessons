# 0026 从 SIP 会话的 SDP 收发音频媒体：脱敏验证摘要

验证日期 2026-11-29，所有时刻为 Asia/Tokyo（JST）。上游固定 `f1b59bf6e85fa529dc0c8ed94a91e17a00cd8afa`。本轮未改库、依赖或官方示例/测试，也没有给上游开 PR。此文件是参考实现实际运行的字段摘录，不是用户本机结果，不是官方示例 stdout，也不是真实话机、浏览器或 Windows 成功记录。完整未脱敏 SDP 只留在非公开验证目录，不在本文件中出现。`a=crypto` 的 inline 密钥是秘密，这里只保留可见占位符 `inline:<redacted>`。

## 环境和命令

- 通过运行发生在 Linux 教学电脑：Debian GNU/Linux 13（trixie），kernel 6.12.113+。不是用户的 Windows。
- rustc 1.100.0 (0ef1bc386 2026-11-09)，cargo 1.100.0 (3acc79c0c 2026-11-05)，显式使用 `+1.100.0`。此提交 `edition = "2024"`。
- 在参考 crate（独立 crate，以 path 依赖该固定提交工作树；不是上游仓库内的 `examples/`）执行：
  - `cargo +1.100.0 build`
  - `cargo +1.100.0 run`
- 已发布练习目录里的 `Cargo.toml` 使用同一固定提交的 git rev。本轮没有再跑一遍 git 依赖编译。
- 编译保留原库三条 `fetch_update` 弃用警告，不是本课改了依赖。
- 运行后用于对照的只读工作树 HEAD 仍是上述固定提交。共享上游克隆保持在 e13b5f2，未检出、未拉取、未改脏。

## 参考实现本轮结果（2026-11-29）

配置从 `RtcConfiguration::sip()` 起步，再只改 `keying = Keying::Sdes`，保持 `Connectivity::Sdp`。这是 README 配方「SIP trunk, SDES-SRTP」。本轮实际加上、因而出现在这次运行里的字段是：

- `bind_ips = [127.0.0.1]`：媒体 `c=` 走环回。字段为空时，直接传输使用默认路由地址。本轮会话 `o=` 仍写出另一个本机地址，公开摘录把 `c=` 与 `o=` 都替换为 `[addr]`。本轮没有做「不加 bind_ips」的对比跑；这一点来自源码说明加上这次实际运行，不是测得的对照。
- `media_capabilities` 限定为 `AudioCapability::pcmu()`，并关闭 video / application。默认 `None` 使用内置 Opus+PCMU，不含 PCMA。发送参数必须与此一致，因为 `RtpCodecParameters::default()` 是空名字、PT 96、时钟 90000。
- 发送时用 `RtpSender::builder` 传入显式非 0 SSRC。`add_transceiver` 把接收 SSRC 初始化为 0。

本课把信令与媒体的边界写成：占位对端产出 offer SDP 字符串，`answer_from_offer_sdp` 吃进该字符串并返回 answer SDP 字符串。对端是同进程里另一个 `PeerConnection`，不是话机。

12:53:56.108–12:54:28.481 JST，`cargo +1.100.0 build` 退出码 0，`Finished dev profile` 约 32.26 秒。stderr 出现原库三条 `fetch_update` 弃用警告。

12:54:33.827–12:54:33.984 JST，`cargo +1.100.0 run` 退出码 0，`Finished dev profile` 约 0.10 秒，墙钟约 0.16 秒。stdout 含：

- offer/answer 以 SDP 字符串交接；协议均为 `RTP/SAVP`，`a=rtpmap:0 PCMU/8000`，`a=sendrecv`，`a=rtcp-mux`
- `has_a=crypto=true`（套件 `AES_CM_128_HMAC_SHA1_80`，公开日志为 `inline:<redacted>|2^31`），`has_a=fingerprint=false`，无 `ice-ufrag` / `ice-pwd` / `ice-lite` / `candidate` / `setup`
- offer 另有 `a=rtcp:[rtcp-port]`；本轮 answer 没有单独的 `a=rtcp:` 行
- `both_peers=Connected`
- `audio_offerer_to_answerer=MediaSample::Audio bytes=160 clock_rate=8000`
- `audio_answerer_to_offerer=MediaSample::Audio bytes=160 clock_rate=8000`
- `PASS: bidirectional MediaSample::Audio`

接收侧 `rtp_timestamp` 各次运行会变，不作为固定断言。

这证明：从 `sip()` 起步再只改 `Keying::Sdes` 的同进程实验，能以 SDP 字符串完成 offer/answer，并把音频样本送到两个方向。不能证明已经从话机或浏览器收到媒体，也不能证明已经接过真实 SIP 信令。

## 官方旁证（须标明起步配置）

同一天 12:54:49.251–12:55:29.256 JST，在固定提交工作树执行 `cargo +1.100.0 test --test connectivity_keying -- --exact sdp_sdes --nocapture`，退出码 0，`Finished test profile` 约 39.95 秒，结果为 `test sdp_sdes ... ok`，`1 passed; 0 failed; 0 ignored; 0 measured; 20 filtered out`。这只跑了 `sdp_sdes`，不是整个测试文件。必须标明：该测试的 `config()` 从 `RtcConfiguration::webrtc()` 覆盖字段，不是本课从 `sip()` 起步的主路径。

## 未测范围

Windows、真实话机、浏览器、公网，以及把 `connectivity` 改成 IceLite、或把 `keying` 改回 `None` / 改成 `Dtls` 的可选延伸，均未在本轮作为及格路径验收。`enable_latching` 只查阅了 README，本轮没有演示 latching。不要把覆盖写成掌握。不要把本课参考实现写成官方示例。已发布的 git 依赖 `Cargo.toml` 未在本轮重新编译运行。
