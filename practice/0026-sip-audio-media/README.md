# 参考实现：从 SIP 会话的 SDP 收发音频媒体

这是第26课的参考实现，供对照学习。**不是官方示例，不是产品，不是 SIP UA，也不是一次电话或浏览器通话。**

请先在全新 crate 里自己写，依赖同一 git 固定提交，跑通后再对照本目录。

## 依赖

rustrtc 固定提交 `f1b59bf6e85fa529dc0c8ed94a91e17a00cd8afa`。站点页眉钉仍是 0.6.4 / e13b5f2，本课代码钉是上面这一份。`Cargo.toml` 已用 git rev。若你已有同一提交的本地克隆，可以改成 path 依赖，但 SHA 必须相同。教学电脑上的通过运行使用的是 path 依赖；本目录这份 git 依赖 `Cargo.toml` 本轮没有再编译运行一遍。

本程序从 `RtcConfiguration::sip()` 起步，再只改 `keying = Keying::Sdes`（`Connectivity::Sdp` 不变）。这是 README 配方「SIP trunk, SDES-SRTP」。另外只加了三件事：

- `bind_ips = [127.0.0.1]`
- 媒体能力限定为 PCMU
- 发送时使用显式非 0 SSRC

不要改 `connectivity`。边界写成 `answer_from_offer_sdp(offer_sdp: &str) -> String`：吃进 offer SDP 字符串，吐出 answer SDP 字符串。实验室对端是同进程里另一个 `PeerConnection`，只是占位，不是话机。通过标准是 SDP 字符串交接、双方 Connected，并且两个方向都收到 `MediaSample::Audio`，退出码 0。只 Connected 或只核对 SDP 不算。

默认标准输出是脱敏后的 SDP。只有设置环境变量 `RUSTRTC_0026_UNREDACTED` 时，才会把未脱敏 SDP 写到该变量给出的路径；不要把那份文件发到公开处。

## Linux 教学电脑上实际执行过的命令

工具链是 rustc/cargo 1.100.0，crate `edition = "2024"`。

```bash
cargo +1.100.0 build
cargo +1.100.0 run
```

2026-11-29，Asia/Tokyo（JST），Debian GNU/Linux 13，kernel 6.12.113+。`cargo +1.100.0 build` 于 12:53:56.108–12:54:28.481 JST 退出码 0，`Finished dev profile` 约 32.26 秒（path 依赖该固定提交工作树）。保留原库三条 `fetch_update` 弃用警告。`cargo +1.100.0 run` 于 12:54:33.827–12:54:33.984 JST 退出码 0，`Finished` 约 0.10 秒，打印 `PASS: bidirectional MediaSample::Audio`，两个方向都收到 `MediaSample::Audio`（各 160 字节，clock_rate 8000）。编译保留上游三条 `fetch_update` 弃用警告。fresh clone 上第一次编译会更久。这不是你的本机记录。

## Windows PowerShell（供你操作，不是 Windows 成功记录）

把本目录拷到一个全新文件夹，不要覆盖已有工程。

```powershell
$ErrorActionPreference = "Stop"
$root = Join-Path $HOME "rustrtc-0026-sip-audio-media-ref"
if (Test-Path $root) { throw "目录已存在，请换全新目录名，不要覆盖。" }
# 先把本参考目录复制到 $root，再：
Set-Location $root
cargo +1.100.0 run
if ($LASTEXITCODE -ne 0) { throw "运行失败，停止。" }
```

分享日志前，删掉完整未脱敏 SDP、地址、端口、SSRC，以及 `a=crypto` 的 inline 密钥。公开摘录应写成可见的 `inline:<redacted>`。
