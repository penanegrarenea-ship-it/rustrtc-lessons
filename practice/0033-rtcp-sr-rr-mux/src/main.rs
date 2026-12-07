//! Lesson 33 path-dep lab: SR/RR fields + SIP RTCP mux troubleshooting.
//! Teaching reference — not an official example, not the user's own program.
//!
//! Proves on Linux teaching box (sip() / Keying::None / PCMU):
//! 1) After RTP flows, observe a Sender Report via RtpSender::subscribe_rtcp
//!    (and RR / report blocks if the topology produces them).
//! 2) Mux contrast: Negotiate when offer omits a=rtcp-mux → answer has a=rtcp:
//!    and no a=rtcp-mux; Require + missing mux → hard error.
//! 3) Does not drive browser / Windows / phone / public NAT.

use anyhow::{anyhow, bail, Result};
use bytes::Bytes;
use rustrtc::config::{AudioCapability, MediaCapabilities, RtcpMuxPolicy};
use rustrtc::media::frame::{AudioFrame, MediaKind as TrackKind, MediaSample};
use rustrtc::media::MediaStreamTrack;
use rustrtc::media::track::{sample_track, SampleStreamSource};
use rustrtc::peer_connection::{PeerConnectionEvent, RtpSender, RtpTransceiver};
use rustrtc::rtp::RtcpPacket;
use rustrtc::{
    MediaKind, PeerConnection, RtcConfiguration, RtpCodecParameters, SdpType, SessionDescription,
    TransceiverDirection,
};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

fn pcmu_params() -> RtpCodecParameters {
    RtpCodecParameters {
        payload_type: 0,
        name: "PCMU".to_string(),
        clock_rate: 8000,
        channels: 1,
    }
}

fn sip_audio_config() -> RtcConfiguration {
    let mut config = RtcConfiguration::sip();
    config.bind_ips = vec!["127.0.0.1".parse().expect("127.0.0.1")];
    config.media_capabilities = Some(MediaCapabilities {
        audio: vec![AudioCapability::pcmu()],
        video: vec![],
        application: None,
        image: vec![],
    });
    config
}

fn install_sender(
    pc: &PeerConnection,
    ssrc: u32,
    stream_id: &str,
) -> (SampleStreamSource, Arc<RtpTransceiver>) {
    let tr = pc.add_transceiver(MediaKind::Audio, TransceiverDirection::SendRecv);
    let (source, track, _) = sample_track(TrackKind::Audio, 200);
    let sender = RtpSender::builder(track, ssrc)
        .stream_id(stream_id.to_string())
        .params(pcmu_params())
        .build();
    tr.set_sender(Some(sender));
    (source, tr)
}

fn pump_pcmu(source: SampleStreamSource, frames: u32) {
    tokio::spawn(async move {
        for n in 0..frames {
            let mut pcm = vec![0u8; 160];
            for (j, b) in pcm.iter_mut().enumerate() {
                *b = ((n.wrapping_mul(17) as usize + j) % 64 + 96) as u8;
            }
            let frame = AudioFrame {
                rtp_timestamp: n.wrapping_mul(160),
                clock_rate: 8000,
                data: Bytes::from(pcm),
                ..AudioFrame::default()
            };
            if source.send(MediaSample::Audio(frame)).is_err() {
                break;
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    });
}

fn redact_sdp_line(line: &str) -> Option<String> {
    let t = line.trim();
    if t.starts_with("m=") {
        let parts: Vec<&str> = t.split_whitespace().collect();
        if parts.len() >= 3 {
            return Some(format!(
                "m={} [port] {} {}",
                parts[0].trim_start_matches("m="),
                parts[2],
                parts[3..].join(" ")
            ));
        }
    }
    if t.starts_with("a=rtpmap:")
        || t.starts_with("a=sendrecv")
        || t.starts_with("a=sendonly")
        || t.starts_with("a=recvonly")
        || t.starts_with("a=rtcp-mux")
        || t.starts_with("a=rtcp:")
        || t.starts_with("a=mid:")
    {
        return Some(t.to_string());
    }
    if t.starts_with("c=") {
        return Some("c=IN IP4 [redacted]".to_string());
    }
    if t.starts_with("a=crypto:") {
        return Some("a=crypto:[tag] [suite] inline:\\<redacted>".to_string());
    }
    if t.starts_with("a=ssrc:") {
        return Some("a=ssrc:[redacted]".to_string());
    }
    None
}

fn print_redacted_sdp(label: &str, sdp: &str) {
    println!("--- redacted SDP ({label}) ---");
    for line in sdp.lines() {
        if let Some(r) = redact_sdp_line(line) {
            println!("{r}");
        }
    }
    println!("--- end ---");
}

fn has_rtcp_mux(sdp: &str) -> bool {
    sdp.lines().any(|l| {
        let t = l.trim();
        t == "a=rtcp-mux" || t.starts_with("a=rtcp-mux:") || t == "a=rtcp-mux-only"
    })
}

async fn mux_negotiate_omit_rtcp_mux() -> Result<()> {
    println!("=== CASE A: sip() Negotiate, offer omits a=rtcp-mux ===");
    let pc = PeerConnection::new(sip_audio_config());
    let _ = install_sender(&pc, 0x11110001, "lab-a");

    let remote_offer = "v=0\r\n\
o=- 1 1 IN IP4 127.0.0.1\r\n\
s=-\r\n\
t=0 0\r\n\
c=IN IP4 127.0.0.1\r\n\
m=audio 8000 RTP/AVP 0\r\n\
a=rtpmap:0 PCMU/8000\r\n\
a=sendrecv\r\n";

    let desc = SessionDescription::parse(SdpType::Offer, remote_offer)?;
    pc.set_remote_description(desc).await?;
    let answer = pc.create_answer().await?;
    let sdp = answer.to_sdp_string();
    print_redacted_sdp("answer Negotiate / offer without rtcp-mux", &sdp);

    if has_rtcp_mux(&sdp) {
        bail!("FAIL: answer must NOT advertise a=rtcp-mux when offer omitted it");
    }
    if !sdp.contains("a=rtcp:") {
        bail!("FAIL: answer without rtcp-mux must advertise a=rtcp:");
    }
    println!("PASS case A: answer has a=rtcp: and no a=rtcp-mux");
    Ok(())
}

async fn mux_require_missing_fails() -> Result<()> {
    println!("=== CASE B: RtcpMuxPolicy::Require, remote m-line missing a=rtcp-mux ===");
    let mut config = sip_audio_config();
    // Contrast only: Require on an otherwise SIP-like config.
    config.rtcp_mux_policy = RtcpMuxPolicy::Require;
    let pc = PeerConnection::new(config);
    let _ = install_sender(&pc, 0x22220002, "lab-b");

    let remote_offer = "v=0\r\n\
o=- 1 1 IN IP4 127.0.0.1\r\n\
s=-\r\n\
t=0 0\r\n\
c=IN IP4 127.0.0.1\r\n\
m=audio 8000 RTP/AVP 0\r\n\
a=rtpmap:0 PCMU/8000\r\n\
a=sendrecv\r\n";

    let desc = SessionDescription::parse(SdpType::Offer, remote_offer)?;
    match pc.set_remote_description(desc).await {
        Ok(()) => bail!("FAIL: Require + missing a=rtcp-mux should error"),
        Err(e) => {
            let msg = format!("{e}");
            println!("expected hard error (truncated): {}", &msg.chars().take(220).collect::<String>());
            if !(msg.contains("no a=rtcp-mux") || msg.contains("RTCP multiplexing is")) {
                bail!("FAIL: error text did not mention missing rtcp-mux / Require: {msg}");
            }
            println!("PASS case B: Require rejects remote m-line without a=rtcp-mux");
        }
    }
    Ok(())
}

fn spawn_audio_counter(pc: PeerConnection, counter: Arc<AtomicUsize>) {
    tokio::spawn(async move {
        while let Some(ev) = pc.recv().await {
            if let PeerConnectionEvent::Track(transceiver) = ev {
                if let Some(receiver) = transceiver.receiver() {
                    let track = receiver.track();
                    let c = counter.clone();
                    tokio::spawn(async move {
                        while let Ok(sample) = track.recv().await {
                            if let MediaSample::Audio(_) = sample {
                                c.fetch_add(1, Ordering::Relaxed);
                            }
                        }
                    });
                }
            }
        }
    });
}

fn observe_rtcp(
    label: &str,
    pkt: &RtcpPacket,
    seen_sr: &mut usize,
    seen_rr: &mut usize,
    first_sr_printed: &mut bool,
    first_rr_printed: &mut bool,
    first_sr_blocks_printed: &mut bool,
) {
    match pkt {
        RtcpPacket::SenderReport(sr) => {
            *seen_sr += 1;
            if !*first_sr_printed {
                *first_sr_printed = true;
                println!(
                    "{label} SenderReport fields (SSRC redacted): \
                     ntp_most={} ntp_least={} rtp_timestamp={} packet_count={} octet_count={} report_blocks={}",
                    sr.ntp_most,
                    sr.ntp_least,
                    sr.rtp_timestamp,
                    sr.packet_count,
                    sr.octet_count,
                    sr.report_blocks.len()
                );
                println!(
                    "{label} SenderReport.compact_ntp()={} (middle 32 bits for LSR)",
                    sr.compact_ntp()
                );
            }
            if !sr.report_blocks.is_empty() && !*first_sr_blocks_printed {
                *first_sr_blocks_printed = true;
                let b = &sr.report_blocks[0];
                println!(
                    "{label} SR embedded ReportBlock (media SSRC redacted): \
                     fraction_lost={} packets_lost={} highest_sequence={} jitter={} \
                     last_sender_report(LSR)={} delay_since_last_sender_report(DLSR)={}",
                    b.fraction_lost,
                    b.packets_lost,
                    b.highest_sequence,
                    b.jitter,
                    b.last_sender_report,
                    b.delay_since_last_sender_report
                );
            }
        }
        RtcpPacket::ReceiverReport(rr) => {
            *seen_rr += 1;
            if !*first_rr_printed {
                *first_rr_printed = true;
                println!(
                    "{label} ReceiverReport: report_blocks={}",
                    rr.report_blocks.len()
                );
                if let Some(b) = rr.report_blocks.first() {
                    println!(
                        "{label} RR ReportBlock (media SSRC redacted): \
                         fraction_lost={} packets_lost={} highest_sequence={} jitter={} \
                         last_sender_report(LSR)={} delay_since_last_sender_report(DLSR)={}",
                        b.fraction_lost,
                        b.packets_lost,
                        b.highest_sequence,
                        b.jitter,
                        b.last_sender_report,
                        b.delay_since_last_sender_report
                    );
                }
            }
        }
        other => {
            println!("{label} other RTCP variant (not SR/RR): {:?}", std::mem::discriminant(other));
        }
    }
}

async fn media_sr_rr() -> Result<()> {
    println!("=== CASE C: bidirectional sip() PCMU; observe RTCP SR/RR ===");
    let offerer = PeerConnection::new(sip_audio_config());
    let answerer = PeerConnection::new(sip_audio_config());

    let (src_o, tr_o) = install_sender(&offerer, 0x33330003, "offer-stream");
    let (src_a, tr_a) = install_sender(&answerer, 0x44440004, "answer-stream");

    let sender_o = tr_o
        .sender()
        .ok_or_else(|| anyhow!("offerer sender missing"))?;
    let sender_a = tr_a
        .sender()
        .ok_or_else(|| anyhow!("answerer sender missing"))?;

    let mut rtcp_o = sender_o.subscribe_rtcp();
    let mut rtcp_a = sender_a.subscribe_rtcp();

    let audio_o = Arc::new(AtomicUsize::new(0));
    let audio_a = Arc::new(AtomicUsize::new(0));
    spawn_audio_counter(offerer.clone(), audio_o.clone());
    spawn_audio_counter(answerer.clone(), audio_a.clone());

    let _ = offerer.create_offer().await?;
    offerer.wait_for_gathering_complete().await;
    let offer = offerer.create_offer().await?;
    offerer.set_local_description(offer.clone())?;
    print_redacted_sdp(
        "offerer local (sip Negotiate first offer)",
        &offer.to_sdp_string(),
    );

    answerer.set_remote_description(offer).await?;
    let _ = answerer.create_answer().await?;
    answerer.wait_for_gathering_complete().await;
    let answer = answerer.create_answer().await?;
    answerer.set_local_description(answer.clone())?;
    print_redacted_sdp("answerer local", &answer.to_sdp_string());
    offerer.set_remote_description(answer).await?;

    pump_pcmu(src_o, 450); // ~9s; first SR delayed 3s then every 3s
    pump_pcmu(src_a, 450);

    let deadline = Instant::now() + Duration::from_secs(14);
    let mut seen_sr = 0usize;
    let mut seen_rr = 0usize;
    let mut first_sr_printed = false;
    let mut first_rr_printed = false;
    let mut first_sr_blocks_printed = false;

    while Instant::now() < deadline {
        tokio::select! {
            pkt = rtcp_o.recv() => {
                match pkt {
                    Ok(p) => observe_rtcp(
                        "offerer_rx",
                        &p,
                        &mut seen_sr,
                        &mut seen_rr,
                        &mut first_sr_printed,
                        &mut first_rr_printed,
                        &mut first_sr_blocks_printed,
                    ),
                    Err(tokio::sync::broadcast::error::RecvError::Lagged(n)) => {
                        println!("offerer_rx rtcp lagged {n}");
                    }
                    Err(tokio::sync::broadcast::error::RecvError::Closed) => {}
                }
            }
            pkt = rtcp_a.recv() => {
                match pkt {
                    Ok(p) => observe_rtcp(
                        "answerer_rx",
                        &p,
                        &mut seen_sr,
                        &mut seen_rr,
                        &mut first_sr_printed,
                        &mut first_rr_printed,
                        &mut first_sr_blocks_printed,
                    ),
                    Err(tokio::sync::broadcast::error::RecvError::Lagged(n)) => {
                        println!("answerer_rx rtcp lagged {n}");
                    }
                    Err(tokio::sync::broadcast::error::RecvError::Closed) => {}
                }
            }
            _ = tokio::time::sleep(Duration::from_millis(100)) => {}
        }
        // Prefer at least one SR; keep going a bit for RR / report blocks.
        if seen_sr >= 1 && seen_rr >= 1 && first_sr_blocks_printed {
            break;
        }
        if seen_sr >= 2 && Instant::now() + Duration::from_secs(2) >= deadline {
            break;
        }
    }

    // Drain a little more wall time for late RR while RTP still flows.
    if seen_sr >= 1 && seen_rr == 0 {
        let extra = Instant::now() + Duration::from_secs(3);
        while Instant::now() < extra {
            tokio::select! {
                pkt = rtcp_o.recv() => {
                    if let Ok(p) = pkt {
                        observe_rtcp(
                            "offerer_rx",
                            &p,
                            &mut seen_sr,
                            &mut seen_rr,
                            &mut first_sr_printed,
                            &mut first_rr_printed,
                            &mut first_sr_blocks_printed,
                        );
                    }
                }
                pkt = rtcp_a.recv() => {
                    if let Ok(p) = pkt {
                        observe_rtcp(
                            "answerer_rx",
                            &p,
                            &mut seen_sr,
                            &mut seen_rr,
                            &mut first_sr_printed,
                            &mut first_rr_printed,
                            &mut first_sr_blocks_printed,
                        );
                    }
                }
                _ = tokio::time::sleep(Duration::from_millis(100)) => {}
            }
            if seen_rr >= 1 {
                break;
            }
        }
    }

    let ao = audio_o.load(Ordering::Relaxed);
    let aa = audio_a.load(Ordering::Relaxed);
    println!("audio_frames offerer_rx={ao} answerer_rx={aa}");
    println!("rtcp_counts seen_sr={seen_sr} seen_rr={seen_rr} sr_had_report_blocks={first_sr_blocks_printed}");

    if ao == 0 && aa == 0 {
        bail!("FAIL: no MediaSample::Audio on either side");
    }
    if seen_sr == 0 {
        bail!("FAIL: no SenderReport observed via RtpSender::subscribe_rtcp");
    }
    if seen_rr == 0 {
        println!(
            "NOTE: no standalone ReceiverReport observed in this topology; \
             stack auto-sends compound SR+CNAME (peer_connection.rs ~7840-7846). \
             RR fields remain on ReportBlock / ReceiverReport in rtp.rs; \
             reception RR may also ride inside SR.report_blocks when present."
        );
    }
    println!(
        "PASS case C: observed SR after RTP (rr_seen={} sr_blocks={})",
        seen_rr > 0,
        first_sr_blocks_printed
    );
    Ok(())
}

#[tokio::main]
async fn main() -> Result<()> {
    println!("lab_start JST-local={}", chrono_now());
    mux_negotiate_omit_rtcp_mux().await?;
    mux_require_missing_fails().await?;
    media_sr_rr().await?;
    println!("lab_end JST-local={} ALL_PASS", chrono_now());
    Ok(())
}

fn chrono_now() -> String {
    let out = std::process::Command::new("date")
        .arg("+%Y-%m-%d %H:%M:%S %Z")
        .output()
        .ok();
    out.and_then(|o| String::from_utf8(o.stdout).ok())
        .map(|s| s.trim().to_string())
        .unwrap_or_else(|| "unknown".into())
}
