# 0027 SIP 音频 NAT 与 RTP Latching（enable_latching）：脱敏验证摘要

验证日期 2026-12-02，所有时刻为 Asia/Tokyo（JST）。上游固定 `f1b59bf6e85fa529dc0c8ed94a91e17a00cd8afa`。本轮未改库、依赖或官方示例/测试，也没有给上游开 PR。此文件是参考实现与官方测试实际运行的字段摘录，不是用户本机结果，不是官方示例 stdout，也不是真实话机、浏览器或 Windows 成功记录。完整未脱敏 SDP 只留在非公开验证目录，不在本文件中出现。地址、端口、SSRC 已替换。本轮主路径是纯 RTP（`Keying::None`），没有 `a=crypto`；若摘录里出现该属性，inline 密钥只保留可见占位符 `inline:<redacted>`。

## 环境和命令

- 通过运行发生在 Linux 教学电脑：Debian GNU/Linux 13（trixie），kernel 6.12.113+。不是用户的 Windows。
- rustc 1.100.0 (0ef1bc386 2026-11-09)，cargo 1.100.0 (3acc79c0c 2026-11-05)，显式使用 `+1.100.0`。此提交 `edition = "2024"`。
- 在参考 crate（独立 crate，以 path 依赖该固定提交工作树；不是上游仓库内的 `examples/`）执行：
  - `cargo +1.100.0 build`
  - `cargo +1.100.0 run`
- 已发布练习目录里的 `Cargo.toml` 使用同一固定提交的 git rev。本轮没有再跑一遍 git 依赖编译。
- 编译保留原库三条 `fetch_update` 弃用警告，不是本课改了依赖。
- 运行后用于对照的只读工作树 HEAD 仍是上述固定提交。共享上游克隆保持在 e13b5f2，未检出、未拉取、未改脏。

## 参考实现本轮结果（2026-12-02）

配置从 `RtcConfiguration::sip()` 起步，再只改 `enable_latching`（先 `true`，再 `false`），保持 `Connectivity::Sdp` 与 `Keying::None`。`sip()` 默认 `enable_latching` 仍是 false，必须显式打开。本轮实际加上、因而出现在这次运行里的字段是：

- `bind_ips = [127.0.0.1]`：媒体 `c=` 走环回。字段为空时，直接传输使用默认路由地址。公开摘录把 `c=` 与 `o=` 都替换为 `[addr]`。
- `media_capabilities` 限定为 `AudioCapability::pcmu()`，并关闭 video / application。发送参数必须与此一致。
- 引擎发送时用 `RtpSender::builder` 传入显式非 0 SSRC。占位对端在 offer 里写 `a=ssrc`，并从真实源端口发送相同 SSRC 的明文 PCMU RTP（PT 0）。

实验室对端是同进程里的 UDP 套接字，不是话机，也不是 SIP UA。offer SDP 的 `c=` / `m=` 报了一个与真实发送端口不同的占位端口（decoy）；随后该占位从另一个本地绑定端口向引擎发 RTP，用来模拟 NAT 映射后的源地址。

08:34:56.226–08:34:58.015 JST，`cargo +1.100.0 build` 退出码 0，`Finished dev profile` 约 1.76 秒。这是同一次会话里库与 crates.io 依赖已经编译完成之后的成功编译；stderr 仍出现原库三条 `fetch_update` 弃用警告。

08:35:09.683–08:35:14.313 JST，`cargo +1.100.0 run` 退出码 0，`Finished dev profile` 约 0.08 秒，墙钟约 4.63 秒。stdout（已去掉未脱敏路径）含：

- offer/answer 以 SDP 字符串交接；协议均为 `RTP/AVP`，`a=rtpmap:0 PCMU/8000`，`a=sendrecv`，`a=rtcp-mux`，有 `a=ssrc:[ssrc]`
- `has_a=crypto=false`，`has_a=fingerprint=false`，无 `ice-ufrag` / `ice-pwd` / `ice-lite` / `candidate` / `setup`
- 两次实验都是 `engine_connected=true`
- 两次实验在占位对端尚未发送 RTP 之前，回程 RTP 都先到达 SDP 里的原端口：`return_rtp_at_sdp_port_before_nat_rtp=true`
- 占位随后各发送 12 个连续序号的 PCMU PT 0 包
- `enable_latching=true`：`return_rtp_at_nat_port=true`，`return_rtp_at_sdp_port_after_nat_rtp=false`，`engine_received=MediaSample::Audio bytes=160 clock_rate=8000`，打印 `PASS enable_latching=true: return RTP followed the real NAT source; engine got MediaSample::Audio`
- `enable_latching=false`：`return_rtp_at_nat_port=false`，`return_rtp_at_sdp_port_after_nat_rtp=true`，引擎仍可收到入站 `MediaSample::Audio`（latching 改的是回程出口，不是入站能否解包），打印 `PASS enable_latching=false: return RTP stayed on the SDP decoy port; NAT port timed out`
- 最后一行：`PASS: enable_latching=true return path followed the NAT source; enable_latching=false stayed on the SDP port`

这证明：在环回上把 offer 端口改成与真实发送端口不同之后，打开 latching 能把回程改到真实源端口；关掉则回程仍打到 SDP 原端口。不能证明已经穿过真实 NAT 或已经从话机收到媒体，也不能证明已经接过真实 SIP 信令。入站 `MediaSample::Audio` 在 `false` 一侧也会出现，不能单独当作 latching 成功的证据。

## 官方旁证（须标明测的是哪一条路径）

同一天 08:31:57.580–08:32:05.578 JST，在固定提交工作树执行 `cargo +1.100.0 test --test rtp_latching_test -- --list`，退出码 0，`Finished test profile` 约 7.94 秒，列出 1 个用例：`test_rtp_latching`。

08:32:10.286–08:32:10.607 JST，执行 `cargo +1.100.0 test --test rtp_latching_test -- --nocapture`，退出码 0，`Finished test profile` 约 0.24 秒，`test test_rtp_latching ... ok`，`1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.04s`。stdout（地址与端口已脱敏）显示：选出两块彼此可达的本地 IPv4；PeerConnection Connected；先在 SDP 指向的初始地址收到数据包；随后从**相同端口、不同 IP** 发送 STUN Binding Request；新地址收到 RTP，打印 `Verified RTP packet on addr2. Latching success!`；再从**不同端口**发 STUN 后，没有把 RTP 改到该端口。

必须标明：该测试从 `RtcConfiguration::sip()` 起步并设置 `enable_latching = true`，但载体是 VP8 视频，触发手段是 STUN，走的是 ICE 层「同端口换 IP」latching，不是本课参考程序用明文 PCMU RTP、改端口来模拟 NAT 映射的那条对称 RTP 路径。不要把「官方测试里不同端口不 latch」写成与本课实验矛盾。

## 未测范围

Windows、真实话机、浏览器、公网 NAT，以及把 `connectivity` 改成 IceLite、或把 `keying` 改成 `Sdes` / `Dtls` 的可选延伸，均未在本轮作为及格路径验收。也没有单独改 `probation_max_packets` 做对照跑（默认 `None`，实现里按 0 处理，首个匹配 RTP 即可立即 latch）。不要把覆盖写成掌握。不要把本课参考实现写成官方示例。已发布的 git 依赖 `Cargo.toml` 未在本轮重新编译运行。


## 教学端口说明（2026-12-06 课后补充）

课文第3节用的 `127.0.0.1:50001`（引擎）、`40001`（decoy）、`40002`（nat）以及教学 SSRC `1111`/`2222` 是**示意数字**，用来讲清协商与 latch 的先后关系。它们**不是**本页上方 2026-12-02 实测对比里的实验室真实端口；本页实测数字与脱敏规则不变。
