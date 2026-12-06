# 0031 GCC 带宽估计（仅音频）— 参考实现

学习用参考，不是你已经写出的作业，也不是官方示例。

## 本课在观测什么

- 主路径：`RtcConfiguration::webrtc()` + `enable_gcc=true` + 纯音频 PCMU
- 给音频 `rtcp_fbs` 加上 `"nack"`（本钉里 `GccBandwidthEstimator` 只在 NACK 开启时挂上）
- 观察：`transport-cc` 协商、`target_bitrate` 离开 `START_BITRATE_BPS`
- **不会**自动改变 PCMU 载荷码率（约 64 kbps CBR）；库不自己限速

## 诚实边界

- 官方 `tests/gcc_twcc.rs` 的回环主测是 VP8 视频；本参考改成只发音频
- `sip()` 默认 `webrtc_extensions=false`，即使 `enable_gcc` 也不会广告 `transport-cc`
- `START/MIN/MAX` 常量是视频尺度（1 Mbps / 150 kbps / 10 Mbps）

## Linux 教学电脑（已跑通的证据环境）

```powershell
# PowerShell 写法（在练习目录）
cargo +1.100.0 build
cargo +1.100.0 run
```

Linux 教学箱实际验证用 path 依赖固定提交工作树；本目录 `Cargo.toml` 写的是 git rev。本轮发布前执行器未再编一遍 git 依赖。

## 通过标准

1. 双方 Connected  
2. SDP 有 transport-cc extmap  
3. `sender.target_bitrate()` 从 `START_BITRATE_BPS` 挪开  
4. 对照：`sip()+enable_gcc` 的 offer 无 transport-cc  

不要声称 Windows / 浏览器 / 公网 / 话机成功。
