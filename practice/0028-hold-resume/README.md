# 参考实现：SIP 媒体重协商（Hold / Resume 方向切换）

这是第28课的参考实现，供对照学习。**不是官方示例，不是产品，不是 SIP UA，也不是一次电话或浏览器通话。**

请先在全新 crate 里自己写，依赖同一 git 固定提交，跑通后再对照本目录。

## 依赖

rustrtc 固定提交 `f1b59bf6e85fa529dc0c8ed94a91e17a00cd8afa`。站点页眉钉仍是 0.6.4 / e13b5f2，本课代码钉是上面这一份。`Cargo.toml` 已用 git rev。若你已有同一提交的本地克隆，可以改成 path 依赖，但 SHA 必须相同。教学电脑上的通过运行使用的是 path 依赖；本目录这份 git 依赖 `Cargo.toml` 本轮没有再编译运行一遍。

本程序从 `RtcConfiguration::sip()` 起步，保持 `Connectivity::Sdp` 与 `Keying::None`。另外只加了三件事：

- `bind_ips = [127.0.0.1]`
- 媒体能力限定为 PCMU
- 发送时使用显式非 0 SSRC

不要改 `connectivity` 或 `keying`。两个 in-process `PeerConnection`，不是话机。通过标准分三相，退出码 0：

1. 初协商 `a=sendrecv`，双向 `MediaSample::Audio`
2. holder `set_direction(SendOnly)` 后第二次 offer/answer；held 的 `packets_sent` 冻结
3. holder `set_direction(SendRecv)` 后第三次协商；双向媒体恢复

只 Connected 或只核对 SDP 不算。`examples/rtp_reinvite_demo.rs` 是 PT/extmap 重映射，不是本课 Hold 判据。

默认标准输出是脱敏后的 SDP。只有设置环境变量 `RUSTRTC_0028_UNREDACTED` 时，才会把未脱敏 SDP 写到该变量给出的路径；不要把那份文件发到公开处。

## Linux 教学电脑上实际执行过的命令

工具链是 rustc/cargo 1.100.0，crate `edition = "2024"`。

```bash
cargo +1.100.0 build
cargo +1.100.0 run
```

2026-12-06，Asia/Tokyo（JST），Debian GNU/Linux 13，kernel 6.12.113+。`cargo +1.100.0 build` 于 05:09:55.721–05:09:57.519 JST 退出码 0，`Finished` 约 1.76 秒（path 依赖）。`cargo +1.100.0 run` 于 05:10:08.554–05:10:13.485 JST 退出码 0，墙钟约 4.93 秒，打印 `PASS: phase1 media + phase2 held-egress-stop + phase3 resume`。编译保留上游三条 `fetch_update` 弃用警告。这不是你的本机记录。

## Windows PowerShell（供你操作，不是 Windows 成功记录）

把本目录拷到一个全新文件夹，不要覆盖已有工程。

```powershell
$ErrorActionPreference = "Stop"
$root = Join-Path $HOME "rustrtc-0028-hold-resume-ref"
if (Test-Path $root) { throw "目录已存在，请换全新目录名，不要覆盖。" }
# 先把本参考目录复制到 $root，再：
Set-Location $root
cargo +1.100.0 run
if ($LASTEXITCODE -ne 0) { throw "运行失败，停止。" }
```

分享日志前，删掉完整未脱敏 SDP、地址、端口和 SSRC。
