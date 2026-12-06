# 参考实现：最小 SIP 音频媒体端（双进程 + SDP 文件）

这是第30课的参考实现，供对照学习。**不是官方示例，不是产品，不是 SIP UA，也不是一次电话或浏览器通话。**

请先在全新 crate 里自己写，依赖同一 git 固定提交，跑通后再对照本目录。

## 依赖

rustrtc 固定提交 `f1b59bf6e85fa529dc0c8ed94a91e17a00cd8afa`。站点页眉钉仍是 0.6.4 / e13b5f2，本课代码钉是上面这一份。`Cargo.toml` 已用 git rev。若你已有同一提交的本地克隆，可以改成 path 依赖，但 SHA 必须相同。教学电脑上的通过运行使用的是 path 依赖；本目录这份 git 依赖 `Cargo.toml` 本轮没有再编译运行一遍。

本程序从 `RtcConfiguration::sip()` 起步（`Connectivity::Sdp` × `Keying::None`），另加：

- `bind_ips = [127.0.0.1]`
- 媒体能力限定为 PCMU
- 发送时使用显式非 0 SSRC

不要改 `connectivity` 或 `keying`（主路径）。单 binary，用 `--role offer|answer` 与 `--dir <exchange>`；SDP 经 `offer.sdp` / `answer.sdp` 文件交换。通过标准：两端协商完成；至少一端（本参考两端都）收到 `MediaSample::Audio`；日志打印脱敏本地 SDP；退出码 0。只 Connected 或只核对 SDP 不算。

## Linux 教学电脑上实际执行过的命令

工具链是 rustc/cargo 1.100.0，crate `edition = "2024"`。

```bash
cargo +1.100.0 build
# 终端 A
cargo +1.100.0 run -- --role answer --dir /tmp/rustrtc-0030-exchange
# 终端 B
cargo +1.100.0 run -- --role offer --dir /tmp/rustrtc-0030-exchange
```

2026-12-06，Asia/Tokyo（JST），Debian GNU/Linux 13，kernel 6.12.113+。`cargo +1.100.0 build` 于 14:39:00.514–14:39:34.811 JST 退出码 0，`Finished` 约 34.12 秒（path 依赖该固定提交工作树）。14:40:40.220–14:40:43.093 JST 用已编译二进制跑两端，两端退出码 0，墙钟约 2.871 秒，两端均打印 `PASS: … MediaSample::Audio`。编译保留上游三条 `fetch_update` 弃用警告。这不是你的本机记录。

## Windows PowerShell（供你操作，不是 Windows 成功记录）

把本目录拷到一个全新文件夹，不要覆盖已有工程。开两个 PowerShell 窗口，共用同一个交换目录。

```powershell
$ErrorActionPreference = "Stop"
$root = Join-Path $HOME "rustrtc-0030-sip-audio-mini-ref"
$ex = Join-Path $env:TEMP "rustrtc-0030-exchange"
if (Test-Path $root) { throw "目录已存在，请换全新目录名，不要覆盖。" }
# 先把本参考目录复制到 $root，再：
New-Item -ItemType Directory -Force -Path $ex | Out-Null
Set-Location $root
# 窗口 A：
cargo +1.100.0 run -- --role answer --dir $ex
# 窗口 B：
cargo +1.100.0 run -- --role offer --dir $ex
if ($LASTEXITCODE -ne 0) { throw "运行失败，停止。" }
```

分享日志前，删掉完整未脱敏 SDP、地址、端口和 SSRC。主路径无 `a=crypto`；若你自行尝试 Sdes，公开摘录应写成可见的 `inline:<redacted>`。
