# SIP 媒体重协商（Hold / Resume 方向切换，不讲信令）

[上一课：0027 SIP 音频 NAT 与 RTP Latching](0027-rtp-latching.html) · [目录](../index.html) · [本课脱敏验证摘要](../assets/0028-hold-resume/VALIDATION.md) · [脱敏 SDP 摘录](../assets/0028-hold-resume/sdp-excerpts.md) · [参考实现](../practice/0028-hold-resume/)

第27课已经把 NAT 下的 RTP latching 讲清楚。本课的增量不是再做一次 latching 对比，也不是再做一次第25课回环或第26课 `sip()+Sdes` 字符串交接，而是：会话已经用 `sip()` 建立起双向音频之后，再用**第二次、第三次** offer/answer 改变方向（Hold 再 Resume），并证明 RTP 真的停了又恢复。第7课已经教过如何**阅读** `a=sendonly` / `recvonly` / `inactive` / `sendrecv`；本课不重讲那些阅读规则，只把方向写进协商并观察 egress。本课不教 SIP 方法、头字段、对话、事务、注册，也不把同进程 PeerConnection 写成话机或 SIP UA。

主路径从 `RtcConfiguration::sip()` 起步（`Connectivity::Sdp` × `Keying::None`）。另外只加本课实验证明需要的字段：`bind_ips = [127.0.0.1]`、媒体能力限定为 PCMU、发送时使用显式非 0 SSRC。密钥刻意保持 `None`，避免把 Hold/Resume 与 SDES 重密钥混在一起（README 约 269–271 行提到 Sdes 重协商可复用密钥，本课只脚注，不作为主路径）。通过标准分三相，退出码 0：① 初协商双方 `a=sendrecv`，双向 `MediaSample::Audio`；② 挂起方 `set_direction(SendOnly)` 后第二次 offer/answer 到达 Stable，被挂起侧 `packets_sent` 冻结；③ `set_direction(SendRecv)` 后第三次协商，双向媒体恢复。只 Connected，或只核对 SDP 方向属性，都不算跑通。这不是话机，不是 SIP UA，不是 rustpbx 或 FreeSWITCH，不是生产项目，也不是第25–27课本身。

官方 `tests/direction_lifecycle_test.rs`、`negotiated_send_direction_test.rs`、`negotiated_send_direction_egress_test.rs` 覆盖 Hold/Resume 语义与 egress 闸门；`tests/rtp_reinvite_comprehensive_test.rs` 用 `sip()` 覆盖方向等 reinvite 用例。必须标明：`tests/ice_hold_renegotiation.rs` 是 ICE + DataChannel 回归（ICE 保持 Connected），**不是**本课音频路径；`examples/rtp_reinvite_demo.rs` / `tests/rtp_reinvite_test.rs` 走 `webrtc()`，主题是 PT/extmap 重映射，demo 甚至不真正发 RTP——一句话提及即可，不要当作本课 Hold 判据。下面的 Windows 步骤供你操作，不是 Windows 成功记录。

本课约30–40分钟。读概念与 API 10 分钟，自己写并运行 15–20 分钟，证据卡与自测 8–10 分钟。可从[第27课](0027-rtp-latching.html)直接进来。不重讲第7课阅读规则，也不重讲第25/26课回环或 SDES 交接。第1课的配置地图见[第1课第3节](0001-overview.html)。

上游固定提交：`f1b59bf6e85fa529dc0c8ed94a91e17a00cd8afa`。站点页眉仍是 0.6.4 / e13b5f2，本课正文只引用这个固定提交。本课**不打补丁，不改上游原例或测试，也不把参考实现写成官方示例。**

2026-12-06，Asia/Tokyo（JST）。已在这台 Linux 教学电脑（Debian GNU/Linux 13，kernel 6.12.113+，rustc/cargo 1.100.0）跑通标明为参考实现的程序：从 `sip()` 起步，保持 `Keying::None`，另加 `bind_ips = 127.0.0.1`、媒体能力限定为 PCMU，以及显式非 0 SSRC。05:10:08.554–05:10:13.485 JST，`cargo +1.100.0 run` 退出码 0，`Finished dev profile` 约 0.09 秒，墙钟约 4.93 秒；三相均 PASS（初协商双向音频；Hold 后 held `packets_sent` 冻结 76→76，holder 仍可 sendonly 发送；Resume 后双向恢复）。同一天成功的 path 依赖编译 05:09:55.721–05:09:57.519 JST，`Finished` 约 1.76 秒。编译保留原库三条 `fetch_update` 弃用警告。已发布的 `Cargo.toml` 使用同一固定提交的 git rev，本轮没有再跑一遍 git 依赖编译。运行后工作树 HEAD 仍是上述固定提交。Windows、真实话机、浏览器、公网、Sdes 重密钥、ICE Hold 未测。

## 1. 什么叫会话建立后的方向重协商

先分清通过标准：

| 算跑通 | 不算跑通 |
| --- | --- |
| 同一进程两个 `PeerConnection`；从 `sip()` 起步，密钥保持 `None` | 生产项目、SIP UA、真实话机、浏览器、rustpbx、FreeSWITCH |
| 三相：双向媒体 → Hold 后 held egress 停 → Resume 后双向恢复 | 只 Connected，或只看到 SDP 里方向属性变了 |
| Hold/Resume 仅以 SDP 字符串交接；传输复用（同 `m=` 端口，无 ICE 重启） | 把本课写成 SIP re-INVITE 头字段课，或抄 `webrtc()` PT 重映射 demo |
| 脱敏后的 SDP 与 `packets_sent` / `MediaSample::Audio` 证据；退出码 0 | 泄漏真实地址、端口、SSRC；把「对端挂起我们」与「我们挂起对端」混写 |

```
图1 · 为什么 Hold 需要第二次 offer/answer
初协商：双方 a=sendrecv，双向 RTP 已在跑
        ↓  用户按 Hold（本课不讲按键/SIP 方法）
仅改本地 transceiver.direction / 本地静音？
        ↓
不够：对端仍按旧协商认为可以发送。RFC 3264 §8 要求修改会话时发出新的 offer
        ↓
挂起方 set_direction(SendOnly) → create_offer 写出 a=sendonly
        ↓  仍是 SDP 字符串交接（像第26课那样搬字符串，不发 INVITE）
被挂起方 create_answer → a=recvonly（answer_direction 映射）
        ↓
双方 set_*_description 回到 Stable 后，egress 闸门才按新协商生效
```

*这是本课要建立的图景，不是抓包图，也不是一次电话。*

[RFC 3264 §8.4](https://www.rfc-editor.org/rfc/rfc3264.html#section-8.4) 写明：要把原先 `sendrecv` 的单播流挂起，应在更新后的 offer 里标成 `sendonly`（若原先是 `recvonly`，则标成 `inactive`）。挂起是**每个方向独立**的；对端不应自动把自己也挂起。协商模型本身仍是 [RFC 3264 §3](https://www.rfc-editor.org/rfc/rfc3264.html#section-3) 的 offer/answer。第7课只教你读这些属性；本课要你写出第二次、第三次协商并证明媒体启停。

## 2. 要接线的 API 与源码位置

先从 `sip()` 起步，不要改 `connectivity` 或 `keying`。`RtpTransceiver::set_direction` 同时写入当前 `direction` 与 `desired_direction`，并清掉 `implicit_direction`（[peer_connection.rs 7079–7083行](https://github.com/restsend/rustrtc/blob/f1b59bf6e85fa529dc0c8ed94a91e17a00cd8afa/src/peer_connection.rs#L7079-L7083)）。远端描述只会走 `set_remote_direction`（7087–7089行），不改我们的 offer 意愿——这正是「我们挂起对端」与「对端挂起我们」必须分开记的原因。

`create_offer`（约 1524行）在 Stable 时从 `desired_direction` 写出 offer 方向；`create_answer` 用 `answer_direction` 映射后再与 `desired_direction` 求交（约 1588、5692行）。映射表在 [6900–6906行](https://github.com/restsend/rustrtc/blob/f1b59bf6e85fa529dc0c8ed94a91e17a00cd8afa/src/peer_connection.rs#L6900-L6906)：`SendOnly → RecvOnly`，`RecvOnly → SendOnly`，`SendRecv`/`Inactive` 保持。答案应用后 `apply_negotiated_send_directions`（1744–1771行）才决定 `send_permitted`：本端方向可发且对端方向可收，才允许 egress。真正闸门是这里，不是 `apply_direction_change`（4648行附近）注释里写的 `sender.pause()` 占位——注释与实现不一致时，以代码为准。

```rust
fn sip_audio_config() -> RtcConfiguration {
    let mut config = RtcConfiguration::sip();
    config.bind_ips = vec!["127.0.0.1".parse().unwrap()];
    config.media_capabilities = Some(MediaCapabilities {
        audio: vec![AudioCapability::pcmu()],
        video: vec![],
        application: None,
        image: vec![],
    });
    config
}

// Hold (RFC 3264 §8.4: previously sendrecv → offer sendonly)
holder.get_transceivers()[0].set_direction(TransceiverDirection::SendOnly);
let (hold_offer, hold_answer) = negotiate(&holder, &held).await;
// hold_offer carries a=sendonly; hold_answer carries a=recvonly
// then: held.packets_sent must freeze; holder may still send

// Resume
holder.get_transceivers()[0].set_direction(TransceiverDirection::SendRecv);
let (resume_offer, resume_answer) = negotiate(&holder, &held).await;
// both a=sendrecv again; bidirectional MediaSample::Audio resumes
```

```
图2 · set_direction → create_offer/answer → Stable → egress 变化
holder.set_direction(SendOnly)
        ↓
create_offer / set_local → SDP 字符串（a=sendonly）
        ↓
held.set_remote(offer) → create_answer / set_local（a=recvonly）
        ↓
holder.set_remote(answer) → 双方 SignalingState::Stable
        ↓
apply_negotiated_send_directions：
  holder: local=sendonly, remote=recvonly → send_permitted=true（仍可发）
  held:   local=recvonly, remote=sendonly → send_permitted=false（出口停）
        ↓
观察 held.sender().packets_sent() 冻结；holder 仍可送到 held 的 MediaSample::Audio
```

*第二次协商必须回到 Stable，egress 闸门才会按新方向生效。*

主键链接：[create_offer](https://github.com/restsend/rustrtc/blob/f1b59bf6e85fa529dc0c8ed94a91e17a00cd8afa/src/peer_connection.rs#L1524)、[set_local_description](https://github.com/restsend/rustrtc/blob/f1b59bf6e85fa529dc0c8ed94a91e17a00cd8afa/src/peer_connection.rs#L1601)、[set_remote_description](https://github.com/restsend/rustrtc/blob/f1b59bf6e85fa529dc0c8ed94a91e17a00cd8afa/src/peer_connection.rs#L1732)、[set_direction](https://github.com/restsend/rustrtc/blob/f1b59bf6e85fa529dc0c8ed94a91e17a00cd8afa/src/peer_connection.rs#L7079)、[answer_direction](https://github.com/restsend/rustrtc/blob/f1b59bf6e85fa529dc0c8ed94a91e17a00cd8afa/src/peer_connection.rs#L6900)、[apply_negotiated_send_directions](https://github.com/restsend/rustrtc/blob/f1b59bf6e85fa529dc0c8ed94a91e17a00cd8afa/src/peer_connection.rs#L1744)、[packets_sent](https://github.com/restsend/rustrtc/blob/f1b59bf6e85fa529dc0c8ed94a91e17a00cd8afa/src/peer_connection.rs#L7610)。官方 Hold 生命周期：[direction_lifecycle_test.rs](https://github.com/restsend/rustrtc/blob/f1b59bf6e85fa529dc0c8ed94a91e17a00cd8afa/tests/direction_lifecycle_test.rs)（我们发起 Hold：`set_direction(SendOnly)`）；egress：[negotiated_send_direction_test.rs](https://github.com/restsend/rustrtc/blob/f1b59bf6e85fa529dc0c8ed94a91e17a00cd8afa/tests/negotiated_send_direction_test.rs)、[negotiated_send_direction_egress_test.rs](https://github.com/restsend/rustrtc/blob/f1b59bf6e85fa529dc0c8ed94a91e17a00cd8afa/tests/negotiated_send_direction_egress_test.rs)。

## 3. 从 Hold 到 Resume 的三相证据

```
图3 · Hold 然后 Resume 与时间轴上的 RTP 启停
时间 →
holder RTP  ############|####################|############
held   RTP  ############|                    |############
            ^           ^                    ^
         初协商       Hold 第二次          Resume 第三次
         sendrecv     offer sendonly       offer sendrecv
                      answer recvonly      answer sendrecv
证据：MediaSample::Audio 双向 → held packets_sent 冻结 → 双向再启
不算：只看到 Connected，或只看到 SDP 属性变了却没有包计数/样本
```

*本课用教学端口示意，不写真实实验地址。传输在三相中复用同一 m= 端口。*

参考运行（Linux 教学电脑，已脱敏）观察到：初协商 offer/answer 均为 `RTP/AVP` + `a=sendrecv` + PCMU PT 0；Hold offer `a=sendonly`、answer `a=recvonly`；Resume 双方回到 `a=sendrecv`。三相 `m=` 端口复用（教学叙述里写成「同侧端口不变」）。本轮 `sip()` 直连路径的 SDP 里没有出现 `a=mid`——这是该配置下的实际序列化结果，不要假设一定有 mid。SSRC 用 `RtpSender::builder` 显式非 0；公开材料不写具体数值。

## 4. 先自己写，再对照参考实现

先在全新 crate 里自己写，依赖同一 git 固定提交。通过标准是三相都观察到媒体证据且退出码 0。写完再对照 [参考实现](../practice/0028-hold-resume/)。

### 4.1 你要完成的检查表

- 从 `sip()` 起步；不改成 `webrtc()`；密钥保持 `None`
- 两个 in-process `PeerConnection`；offer/answer 仅 SDP 字符串
- Hold：`set_direction(SendOnly)`；Resume：`set_direction(SendRecv)`
- 证明：双向 `MediaSample::Audio` → held `packets_sent` 冻结 → 双向恢复
- 脱敏：地址、端口、SSRC；未设置 `RUSTRTC_0028_UNREDACTED` 时不要落盘未脱敏 SDP

### 4.2 Linux 教学电脑上实际执行过的命令

工具链 rustc/cargo 1.100.0。参考 crate 使用 path 依赖该固定提交工作树。

```bash
cargo +1.100.0 build
cargo +1.100.0 run
```

2026-12-06，Asia/Tokyo（JST），Debian GNU/Linux 13。build 05:09:55.721–05:09:57.519 JST 退出 0（约 1.76 秒）；run 05:10:08.554–05:10:13.485 JST 退出 0，墙钟约 4.93 秒。官方旁证同日：`direction_lifecycle_test`（6）、`negotiated_send_direction_egress_test`（7）、`negotiated_send_direction_test`（10）、`sdp_session_direction_test`（7）、`rtp_reinvite_comprehensive_test`（25）全部 passed。详情见 [VALIDATION.md](../assets/0028-hold-resume/VALIDATION.md)。

### 4.3 Windows PowerShell（供你操作，不是 Windows 成功记录）

沿用已有 Git 和 Rust。目录存在就停止，不覆盖你原来的工程。

```powershell
$ErrorActionPreference = "Stop"
$root = Join-Path $HOME "rustrtc-0028-hold-resume"
if (Test-Path $root) { throw "目录已存在，请换全新目录名，不要覆盖。" }
New-Item -ItemType Directory -Path $root | Out-Null
Set-Location $root
# 把参考实现或你自己写的 crate 放到这个目录后：
cargo +1.100.0 run
if ($LASTEXITCODE -ne 0) { throw "运行失败，停止。" }
```

分享日志前，删掉完整未脱敏 SDP、地址、端口和 SSRC。本轮主路径没有 `a=crypto`；若你做了 SDES 延伸，公开摘录须写成可见的 `inline:<redacted>`。

## 5. 容易误判的边界

不要把「对端把我们挂起」（远端 offer `sendonly`，我们答 `recvonly`，我们的 egress 停）和「我们挂起对端」（我们 offer `sendonly`，对端答 `recvonly`，对端 egress 停）写成同一种意图。官方 `direction_lifecycle_test` 对这两种生命周期都有用例；本课参考实现演示的是**我们发起 Hold**。

也不要把 `examples/rtp_reinvite_demo.rs` 的 PT/extmap 重映射、或 `ice_hold_renegotiation.rs` 的 ICE+DataChannel 回归，抄成本课音频 Hold 实验。`apply_direction_change` 里的 pause/resume 注释是占位；真正停发包的是 `send_permitted`。Sdes 重协商复用密钥（README 269–271行）存在，但本课主路径保持 `Keying::None`。不要重讲第25课回环或第26课 SDES 交接当作本课已完成；也不要重讲第7课的阅读规则。

## 6. 交一张证据卡，独立自测

```
图 · 什么算本轮证据，什么不算
算：参考实现在 Linux 教学电脑上退出码 0（05:10:08 JST 的 cargo run）
算：三相 SDP 字符串交接；协议 RTP/AVP，PCMU PT 0；Hold=sendonly/recvonly；Resume=sendrecv
算：phase1 双向 MediaSample::Audio；phase2 held packets_sent 冻结；phase3 双向恢复
算：从 sip() 起步，Keying::None；另加 bind_ips、PCMU 能力、显式非 0 SSRC
不算：只 Connected 或只核对方向属性；把 ice_hold_renegotiation / rtp_reinvite_demo 抄成本课
不算：把同进程 PC 写成话机或 SIP UA；泄漏真实地址、端口、SSRC
不算：Windows / 真实话机 / 公网 / Sdes 重密钥 / ICE Hold 成功；已经掌握
```

证据边界只对这次固定提交上的参考运行负责，不是掌握声明。

### 6.1 证据卡

| 项目 | 你要填写的证据 |
| --- | --- |
| 版本与环境 | 上游 SHA、实际系统/工具链、是自己跑通还是只读了课文或参考实现 |
| 配置写法 | 是否从 sip() 起步且 Keying::None；实际加了哪些字段；有没有误改成 webrtc() |
| 三相 SDP | 初协商 / Hold / Resume 的方向属性；是否仍是 RTP/AVP；端口是否复用 |
| 媒体证据 | phase1 是否双向 MediaSample::Audio；Hold 时 held packets_sent 是否冻结；Resume 是否恢复；退出码 |
| 路径区分 | 有没有把 ice_hold_renegotiation 或 rtp_reinvite_demo 整段抄来 |
| 秘密材料 | 分享前是否已去掉完整未脱敏 SDP、地址、端口和 SSRC |
| 结论边界 | 已证实哪一步；有没有写成话机、SIP UA、公网或已经掌握 |

你的退出码若与本轮参考实现相同，只说明同一提交上这条环回 Hold/Resume 路径仍然可跑，不是已经掌握。可选延伸（对端发起 Hold、或 `inactive`、或 Keying::Sdes）只需一段尝试，不是及格要求。

### 6.2 八道自测

先遮住答案。每题都可单独判断，不需要等待聊天回复下一题。八道答案篇幅相同。

### 第1题

什么叫本课的 Hold / Resume？和只读方向属性有什么不同？

<details>
<summary>显示第1题答案</summary>
<p>本课增量是建立后第二、三次offer/answer改方向：Hold再Resume。RFC 3264§8.4规定原先sendrecv用sendonly挂起。sip()两PC只交接SDP，不讲SIP方法。只Connected或只看SDP不算；须证明RTP启停再启。</p>
</details>

### 第2题

本课主路径从哪套配置起步？为什么保持 Keying::None？

<details>
<summary>显示第2题答案</summary>
<p>从sip()起步，选路仍是Sdp，密钥仍是None。另加bind_ips=127.0.0.1、限PCMU、显式非0 SSRC。不改成webrtc()。README的Sdes重密钥不在主路径；本课保持Keying::None，避免把Hold与重密钥混在一起讲清。</p>
</details>

### 第3题

本课怎样才算跑通？只 Connected 或只核对 SDP 可以吗？

<details>
<summary>显示第3题答案</summary>
<p>通过标准分三相：初协商sendrecv双向MediaSample::Audio；holder设SendOnly后held的packets_sent冻结；再设SendRecv后双向恢复。只等到Connected，或只看到方向属性变化，都不算证明媒体真正启停再启。</p>
</details>

### 第4题

挂起方应 offer 什么方向？answer_direction 怎样映射？

<details>
<summary>显示第4题答案</summary>
<p>挂起方对原先sendrecv流应offer sendonly。answer_direction把SendOnly映射成RecvOnly；create_answer再与desired求交，held答recvonly。勿把对端挂起我们与我们挂起对端混成同一种意图。</p>
</details>

### 第5题

egress 真正靠什么停下？注释里的 pause 可信吗？

<details>
<summary>显示第5题答案</summary>
<p>答案应用后走apply_negotiated_send_directions：本端可发且对端可收才允许egress。held答recvonly后send_permitted为假，packets_sent不再增。pause注释只是占位语句；真正闸门须以代码为准。</p>
</details>

### 第6题

本课用什么信号证明媒体启停？mid / 端口有何表现？

<details>
<summary>显示第6题答案</summary>
<p>本课看packets_sent与MediaSample::Audio：Hold时held出口冻结，holder仍可sendonly发送；Resume后双方再收。sip直连可能无a=mid；m=端口应复用无ICE重启。rtp_reinvite_demo是PT题。</p>
</details>

### 第7题

官方哪些测试相关？哪些不要抄成本课实验？

<details>
<summary>显示第7题答案</summary>
<p>官方direction_lifecycle与negotiated_send_direction覆盖Hold；ice_hold是ICE+DataChannel回归，非本课音频。rtp_reinvite_demo的PT重映射是另题。勿把那些测试整段抄成本课实验体。</p>
</details>

### 第8题

分享日志时要脱敏什么？Windows 命令算不算成功记录？

<details>
<summary>显示第8题答案</summary>
<p>公开日志须脱敏地址、端口与SSRC；主路径无a=crypto。Windows命令只供操作，不是成功记录。未测真实话机、公网、Sdes重密钥与ICE Hold。分享前勿写私有仓或Notion链接。本课只验证环回方向切换，并非一次真实电话呼叫的全流程与已掌握声明。</p>
</details>

### 6.3 间隔回忆与来源

明天先不看代码，写出本课的通过标准（三相：双向媒体 → Hold 后 held egress 停 → Resume 后双向恢复；只 Connected 或只核对 SDP 不算），并画出「set_direction → offer/answer 字符串 → Stable → send_permitted」的顺序。隔一天再默写：挂起方对原先 sendrecv 应 offer sendonly；answer_direction 把 SendOnly 映射为 RecvOnly；真正闸门是 send_permitted 而不是注释里的 pause。可以把你的证据卡发来，再针对实际缺口继续提问，不因课文已经写完就自动记为掌握。

- [set_direction 7079–7083行](https://github.com/restsend/rustrtc/blob/f1b59bf6e85fa529dc0c8ed94a91e17a00cd8afa/src/peer_connection.rs#L7079-L7083)、[answer_direction 6900–6906行](https://github.com/restsend/rustrtc/blob/f1b59bf6e85fa529dc0c8ed94a91e17a00cd8afa/src/peer_connection.rs#L6900-L6906)、[apply_negotiated_send_directions 1744–1771行](https://github.com/restsend/rustrtc/blob/f1b59bf6e85fa529dc0c8ed94a91e17a00cd8afa/src/peer_connection.rs#L1744-L1771)、[create_offer](https://github.com/restsend/rustrtc/blob/f1b59bf6e85fa529dc0c8ed94a91e17a00cd8afa/src/peer_connection.rs#L1524)、[set_local_description](https://github.com/restsend/rustrtc/blob/f1b59bf6e85fa529dc0c8ed94a91e17a00cd8afa/src/peer_connection.rs#L1601)、[set_remote_description](https://github.com/restsend/rustrtc/blob/f1b59bf6e85fa529dc0c8ed94a91e17a00cd8afa/src/peer_connection.rs#L1732)。
- [direction_lifecycle_test.rs](https://github.com/restsend/rustrtc/blob/f1b59bf6e85fa529dc0c8ed94a91e17a00cd8afa/tests/direction_lifecycle_test.rs)、[negotiated_send_direction_test.rs](https://github.com/restsend/rustrtc/blob/f1b59bf6e85fa529dc0c8ed94a91e17a00cd8afa/tests/negotiated_send_direction_test.rs)、[negotiated_send_direction_egress_test.rs](https://github.com/restsend/rustrtc/blob/f1b59bf6e85fa529dc0c8ed94a91e17a00cd8afa/tests/negotiated_send_direction_egress_test.rs)、[sdp_session_direction_test.rs](https://github.com/restsend/rustrtc/blob/f1b59bf6e85fa529dc0c8ed94a91e17a00cd8afa/tests/sdp_session_direction_test.rs)、[rtp_reinvite_comprehensive_test.rs](https://github.com/restsend/rustrtc/blob/f1b59bf6e85fa529dc0c8ed94a91e17a00cd8afa/tests/rtp_reinvite_comprehensive_test.rs)。
- [RFC 3264 §8.4](https://www.rfc-editor.org/rfc/rfc3264.html#section-8.4) Hold；[§3](https://www.rfc-editor.org/rfc/rfc3264.html#section-3) offer/answer；README Sdes 重密钥脚注 [269–271行](https://github.com/restsend/rustrtc/blob/f1b59bf6e85fa529dc0c8ed94a91e17a00cd8afa/README.md#L269-L271)（非本课主路径）。
- [第27课](0027-rtp-latching.html)、[第7课](0007-sdp-directions.html)：对照用，不把阅读规则或 latching 结论抄成 Hold 已掌握。
- [本轮脱敏验证摘要](../assets/0028-hold-resume/VALIDATION.md)、[脱敏 SDP 摘录](../assets/0028-hold-resume/sdp-excerpts.md)、[参考实现](../practice/0028-hold-resume/)。
