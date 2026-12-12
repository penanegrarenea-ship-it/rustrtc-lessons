# 0034 RTCP 的名字、两块钟和挂断 — VALIDATION（Linux 教学电脑）

时区：Asia/Tokyo（JST）。固定提交：`f1b59bf6e85fa529dc0c8ed94a91e17a00cd8afa`。  
验证目录：`/workspace/rustrtc-0034-rtcp-sdes-clocks-bye-validation`（path 依赖 pin 工作树）。  
共享克隆 `/workspace/rustrtc` 保持 `e13b5f2` 未动。pin 工作树只读。

## 命令（Linux 教学箱已跑）

```bash
cd /workspace/rustrtc-0034-rtcp-sdes-clocks-bye-validation
cargo +1.100.0 build --release
# BUILD_START 2026-12-12 11:34:28 JST → BUILD_END 11:34:34 JST，BUILD_EXIT:0

./target/release/rtcp-sdes-clocks-bye-lab
# RUN_START 2026-12-12 11:34:36 JST → RUN_END 11:34:46 JST，RUN_EXIT:0
```

公开 Cargo.toml 为 git rev；本轮**未**再编 git 依赖。本课 `sip()`/`Keying::None`，未钉 rcgen。

## 结果摘要

- offer / answer 脱敏 SDP 均含 `a=ssrc:[redacted] cname:lesson34-alice|lesson34-bob`
- `CHECK offer_has_a_ssrc_cname=true` / `answer_has_a_ssrc_cname=true`
- `audio_frames offerer_rx=350 answerer_rx=350`
- 首条 SR（SSRC 已脱敏）：`ntp_most=4006031679 ntp_least=992137445 rtp_timestamp=1527740064 packet_count=143 octet_count=22880 report_blocks=0 compact_ntp=826227490`
- `143 × 160 = 22880`（PCMU 载荷）
- 墙钟换算（自检）：`2026-12-12 11:34:39.231 JST`（落在本次 RUN 窗口内）
- RR 示例：`fraction_lost=0 packets_lost=0 jitter=9 LSR=0 DLSR=0`
- `subscribe_rtcp_seen_sdes=0` / `subscribe_rtcp_seen_bye=0`（`rtcp_targets_sender` 对 SDES/BYE 走 `_ => false`；**未**做网线抓包，**不**声称本跑次在线上看到 BYE）
- `PASS` / `ALL_PASS`

## 第33课实验室数字（本课讲解墙钟时继续引用）

2026-12-07 RUN：`ntp_most=4005596024 ntp_least=1812476198 rtp_timestamp=2640103041 packet_count=143 octet_count=22880 compact_ntp=2339925000` → `2026-12-07 10:33:44.422 JST`；`143×160=22880`；RR `LSR=0 DLSR=0`。

## 未证明

- Windows / 浏览器 / 话机 / 公网 NAT
- git-dep 再编译
- 用户已独立写出第30课小程序或第25–28课证据卡已验收
- BYE / SDES 经 `subscribe_rtcp` 交付；BYE 在 UDP 线上出现（本跑次无抓包）
