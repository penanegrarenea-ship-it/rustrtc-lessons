# 0033 SR/RR 与 SIP RTCP mux 排障 — 参考实现

学习用参考，**不是**你已经独立写完的程序，也不是官方示例。

## 做什么

同进程 `RtcConfiguration::sip()` + PCMU：

1. **Case A**：offer 省略 `a=rtcp-mux` → answer 有 `a=rtcp:`、无 `a=rtcp-mux`（对齐官方单元测）。
2. **Case B**：`RtcpMuxPolicy::Require` + 远端缺 mux → `set_remote_description` 硬失败。
3. **Case C**：双向 PCMU，经 `RtpSender::subscribe_rtcp` 观察对端 SR/RR 字段。

## 命令

Windows 11 PowerShell（本机操作，非本课 Linux 证据）：

```powershell
cargo +1.100.0 build
cargo +1.100.0 run
```

Linux 教学箱证据用 path 依赖钉 `f1b59bf`；公开 Cargo.toml 为 git rev。执行器本轮**未**再编 git 依赖。

## 诚实边界

- 未测 Windows / 浏览器 / 话机 / 公网 NAT。
- NACK/PLI/FIR/REMB/TWCC 与 XR（RFC 3611）不在本课核心。
- 不声称第30课作业已写完或第25–28课证据卡已验收。
