# 0033 SR/RR 字段与 SIP RTCP mux 排障 — VALIDATION（Linux 教学电脑）

时区：Asia/Tokyo（JST）。固定提交：`f1b59bf6e85fa529dc0c8ed94a91e17a00cd8afa`。  
验证目录：`/workspace/rustrtc-0033-rtcp-sr-rr-mux-validation`（path 依赖 pin 工作树）。  
共享克隆 `/workspace/rustrtc` 保持 `e13b5f2` 未动。pin 工作树只读。

## 命令（Linux 教学箱已跑）

```bash
cd /workspace/rustrtc-0033-rtcp-sr-rr-mux-validation
cargo build --release
# REBUILD_START 2026-12-07 10:33:34 JST → REBUILD_END 10:33:39 JST，BUILD_EXIT:0

./target/release/rtcp-sr-rr-mux-lab
# RUN_START 2026-12-07 10:33:41 JST → RUN_END 10:33:53 JST，RUN_EXIT:0
```

官方单元测：

```bash
cd /workspace/rustrtc-0020-audio-saver
cargo test --lib rtp_mode_answer_omits_rtcp_mux_when_offer_omits_it -- --nocapture
# UNIT_START 2026-12-07 10:32:55 JST → UNIT_END 10:32:56 JST，EXIT:0，1 passed
```

公开 Cargo.toml 为 git rev；本轮**未**再编 git 依赖。本课 `sip()`/`Keying::None`，未钉 rcgen。

## 结果摘要

### Case A（Negotiate / offer 无 mux）
- answer 脱敏：`a=rtcp:42964`（端口随跑次变，课内写 `[port]`），**无** `a=rtcp-mux`
- `PASS case A`

### Case B（Require / 缺 mux）
- 硬错误（截断）：`remote m-line Audio ... has no a=rtcp-mux, and RTCP multiplexing is required (rtcp_mux_policy Require, or full ICE)`
- `PASS case B`

### Case C（双向 PCMU + subscribe_rtcp）
- offerer Negotiate 首 offer：同时有 `a=rtcp-mux` 与 `a=rtcp:[port]`（保留非复用后备端口）
- answerer：`a=rtcp-mux`（offer 已 mux 时应答复用）
- `audio_frames offerer_rx=450 answerer_rx=450`
- `rtcp_counts seen_sr=6 seen_rr=6`
- 首条 RR ReportBlock（SSRC 已脱敏）：`fraction_lost=0 packets_lost=0 highest_sequence=51274 jitter=8 LSR=0 DLSR=0`
- 首条 SR（SSRC 已脱敏）：`ntp_most=4005596024 ntp_least=1812476198 rtp_timestamp=2640103041 packet_count=143 octet_count=22880 report_blocks=0`；`compact_ntp=2339925000`
- 本拓扑观察到的独立 RR；该次 SR 的 `report_blocks` 为空（诚实记录）
- `PASS case C` / `ALL_PASS`

## 未证明

- Windows / 浏览器 / 话机 / 公网 NAT
- git-dep 再编译
- 用户已独立写出第30课小程序或第25–28课证据卡已验收
- NACK/PLI/FIR/REMB/TWCC 路径；XR（RFC 3611）解析（库跳过）
