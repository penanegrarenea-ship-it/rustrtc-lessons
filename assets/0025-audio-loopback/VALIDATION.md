# 0025 sip() 同进程音频回环：脱敏验证摘要

验证日期 2026-11-29，所有时刻为 Asia/Tokyo（JST）。上游固定 `f1b59bf6e85fa529dc0c8ed94a91e17a00cd8afa`。本轮未改库、依赖或官方示例/测试，也没有给上游开 PR。此文件是参考实现实际运行的字段摘录，不是用户本机结果，不是官方示例 stdout，也不是真实话机、浏览器或 Windows 成功记录。完整未脱敏 SDP 只留在非公开验证目录，不在本文件中出现。

## 环境和命令

- 通过运行发生在 Linux 教学电脑：Debian GNU/Linux 13（trixie），kernel 6.12.113+。不是用户的 Windows。
- rustc 1.100.0 (0ef1bc386 2026-11-09)，cargo 1.100.0 (3acc79c0c 2026-11-05)，显式使用 `+1.100.0`。此提交 `edition = "2024"`。
- 在参考 crate（独立 crate，不是上游仓库内的 `examples/`）执行：
  - `cargo +1.100.0 build`
  - `cargo +1.100.0 run`
- 本轮编译使用了同一固定提交上此前已编译过的 `rustrtc` 库产物，所以这次主要是编译本 crate。fresh clone 上第一次编译会更久。
- 编译保留原库三条 `fetch_update` 弃用警告，不是本课改了依赖。
- 运行后用于对照的只读工作树 HEAD 仍是上述固定提交。共享上游克隆保持在 e13b5f2，未检出、未拉取、未改脏。

## 参考实现本轮结果（2026-11-29）

配置从 `RtcConfiguration::sip()` 起步，保持 `Connectivity::Sdp` × `Keying::None`。本轮证明需要、因而加上的字段是：

- `bind_ips = [127.0.0.1]`：媒体 `c=` 走环回。字段为空时，直接传输使用默认路由地址。本轮会话 `o=` 仍写出另一个本机地址，公开摘录把 `c=` 与 `o=` 都替换为 `[addr]`。
- `media_capabilities` 限定为 `AudioCapability::pcmu()`，并关闭 video / application。默认 `None` 使用内置 Opus+PCMU，不含 PCMA。发送参数必须与此一致，因为 `RtpCodecParameters::default()` 是空名字、PT 96、时钟 90000。
- 发送时用 `RtpSender::builder` 传入显式非 0 SSRC。`add_transceiver` 把接收 SSRC 初始化为 0。

11:12:43–11:12:47 JST，`cargo +1.100.0 build` 退出码 0，`Finished dev profile` 约 3.85 秒。stderr 出现原库三条 `fetch_update` 弃用警告。

11:15:53.216–11:15:53.321 JST，`cargo +1.100.0 run` 退出码 0，`Finished dev profile` 约 0.07 秒，墙钟约 0.10 秒。stdout 含：

- offer/answer 协议均为 `RTP/AVP`，`a=rtpmap:0 PCMU/8000`，`a=sendrecv`，`a=rtcp-mux`
- `has_a=crypto=false`，`has_a=fingerprint=false`，无 `ice-ufrag` / `ice-pwd` / `ice-lite` / `candidate` / `setup`
- offer 另有 `a=rtcp:[rtcp-port]`；本轮 answer 没有单独的 `a=rtcp:` 行
- `both_peers=Connected`
- `first_audio_sample=MediaSample::Audio bytes=160 clock_rate=8000`
- `PASS: first audio sample arrived`

接收侧 `rtp_timestamp` 各次运行会变，不作为固定断言。同一二进制在 11:13:29 JST 的另一次直接运行同样退出码 0，并再次收到 `MediaSample::Audio`（160 字节）。

这证明：从 `sip()` 起步的同进程纯 RTP 回环能把音频样本送到对端。不能证明已经从话机或浏览器收到媒体，也不能证明 SRTP。

## 未测范围

Windows、真实话机、浏览器、公网，以及把 `keying` 改成 Sdes 或 Dtls 的可选延伸，均未在本轮作为及格路径验收。不要把覆盖写成掌握。不要把本课参考实现写成官方示例。
