# 参考实现：SIP 音频 NAT 与 RTP Latching（enable_latching）

这是第27课的参考实现，供对照学习。**不是官方示例，不是产品，不是 SIP UA，也不是一次电话或浏览器通话。**

请先在全新 crate 里自己写，依赖同一 git 固定提交，跑通后再对照本目录。

## 依赖

rustrtc 固定提交 `f1b59bf6e85fa529dc0c8ed94a91e17a00cd8afa`。站点页眉钉仍是 0.6.4 / e13b5f2，本课代码钉是上面这一份。`Cargo.toml` 已用 git rev。若你已有同一提交的本地克隆，可以改成 path 依赖，但 SHA 必须相同。教学电脑上的通过运行使用的是 path 依赖；本目录这份 git 依赖 `Cargo.toml` 本轮没有再编译运行一遍。

本程序从 `RtcConfiguration::sip()` 起步，再只改 `enable_latching`（先 `true`，再 `false`）。`Connectivity::Sdp` 与 `Keying::None` 都不变。`sip()` 默认 `enable_latching` 为 false，必须显式设置。另外只加了三件事：

- `bind_ips = [127.0.0.1]`
- 媒体能力限定为 PCMU
- 发送时使用显式非 0 SSRC

不要改 `connectivity` 或 `keying`。实验室对端是同进程里的 UDP 套接字占位，不是话机：offer SDP 的 `c=` / `m=` 报一个不会用来发包的占位端口，然后从另一个本地端口向引擎发 PCMU PT 0。通过标准是同一程序里对比两次，并且退出码 0：

- `enable_latching = true`：真实源端口收到回程 RTP，且引擎收到 `MediaSample::Audio`
- `enable_latching = false`：回程仍打到 SDP 原端口，真实源端口在短超时内收不到

只 Connected 或只核对 SDP 不算。官方 `tests/rtp_latching_test.rs` 也从 `sip()` 打开 latching，但用的是 VP8 和 STUN，并且是同一端口换 IP；不要整段抄来当本课音频实验。

默认标准输出是脱敏后的 SDP。只有设置环境变量 `RUSTRTC_0027_UNREDACTED` 时，才会把未脱敏 SDP 写到该变量给出的路径；不要把那份文件发到公开处。

## Linux 教学电脑上实际执行过的命令

工具链是 rustc/cargo 1.100.0，crate `edition = "2024"`。

```bash
cargo +1.100.0 build
cargo +1.100.0 run
```

2026-12-02，Asia/Tokyo（JST），Debian GNU/Linux 13，kernel 6.12.113+。`cargo +1.100.0 build` 于 08:34:56.226–08:34:58.015 JST 退出码 0，`Finished dev profile` 约 1.76 秒（path 依赖该固定提交工作树；同一次会话里库与依赖已经编译过）。保留原库三条 `fetch_update` 弃用警告。`cargo +1.100.0 run` 于 08:35:09.683–08:35:14.313 JST 退出码 0，`Finished` 约 0.08 秒，墙钟约 4.63 秒，打印 `PASS: enable_latching=true return path followed the NAT source; enable_latching=false stayed on the SDP port`。编译保留上游三条 `fetch_update` 弃用警告。fresh clone 上第一次编译会更久。这不是你的本机记录。

## Windows PowerShell（供你操作，不是 Windows 成功记录）

把本目录拷到一个全新文件夹，不要覆盖已有工程。

```powershell
$ErrorActionPreference = "Stop"
$root = Join-Path $HOME "rustrtc-0027-rtp-latching-ref"
if (Test-Path $root) { throw "目录已存在，请换全新目录名，不要覆盖。" }
# 先把本参考目录复制到 $root，再：
Set-Location $root
cargo +1.100.0 run
if ($LASTEXITCODE -ne 0) { throw "运行失败，停止。" }
```

分享日志前，删掉完整未脱敏 SDP、地址、端口和 SSRC。若日志里出现 `a=crypto`，公开摘录应写成可见的 `inline:<redacted>`。
