//! Lesson 34 path-dep lab: RTCP SDES CNAME, NTP vs RTP clocks, BYE.
//! Teaching reference — not an official example, not the user's own program.
//!
//! Proves on Linux teaching box (sip() / Keying::None / PCMU):
//! 1) SDP carries `a=ssrc:<ssrc> cname:<cname>` (ssrc redacted in prints).
//! 2) After RTP flows, observe SenderReport NTP + RTP timestamp fields.
//! 3) Attempt to observe SourceDescription (SDES) and Goodbye (BYE) via
//!    RtpSender::subscribe_rtcp — expect filter (rtcp_targets_sender `_ => false`).
//! 4) Does not drive browser / Windows / phone / public NAT.

use anyhow::{anyhow, bail, Result};
use bytes::Bytes;
use rustrtc::config::{AudioCapability, MediaCapabilities};
use rustrtc::media::MediaStreamTrack;
use rustrtc::media::frame::{AudioFrame, MediaKind as TrackKind, MediaSample};
use rustrtc::media::track::{sample_track, SampleStreamSource};
use rustrtc::peer_connection::{PeerConnectionEvent, RtpSender, RtpTransceiver};
use rustrtc::rtp::RtcpPacket;
use rustrtc::{
    MediaKind, PeerConnection, RtcConfiguration, RtpCodecParameters, SessionDescription,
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

fn sip_audio_config(cname: &str) -> RtcConfiguration {
    let mut config = RtcConfiguration::sip();
    config.bind_ips = vec!["127.0.0.1".parse().expect("127.0.0.1")];
    config.cname = Some(cname.to_string());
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
    cname: &str,
) -> (SampleStreamSource, Arc<RtpTransceiver>) {
    let tr = pc.add_transceiver(MediaKind::Audio, TransceiverDirection::SendRecv);
    let (source, track, _) = sample_track(TrackKind::Audio, 200);
    let sender = RtpSender::builder(track, ssrc)
        .stream_id(stream_id.to_string())
        .params(pcmu_params())
        .cname(cname.to_string())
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

fn redact_sdp(label: &str, sdp: &str) {
    println!("--- SDP {label} (redacted) ---");
    for line in sdp.lines() {
        let t = line.trim();
        if t.starts_with("m=") {
            let parts: Vec<&str> = t.split_whitespace().collect();
            if parts.len() >= 3 {
                println!(
                    "m={} [port] {} {}",
                    parts[0].trim_start_matches("m="),
                    parts[2],
                    parts[3..].join(" ")
                );
            }
            continue;
        }
        if t.starts_with("c=") {
            println!("c=IN IP4 [redacted]");
            continue;
        }
        if t.starts_with("a=candidate:") || t.starts_with("a=ice-") || t.starts_with("a=fingerprint:") {
            continue;
        }
        if t.starts_with("a=crypto:") {
            println!("a=crypto:[tag] [suite] inline:<redacted>");
            continue;
        }
        if t.starts_with("a=ssrc:") {
            // Keep cname text; redact numeric SSRC and msid ids.
            if let Some(rest) = t.strip_prefix("a=ssrc:") {
                if let Some((num, attr)) = rest.split_once(' ') {
                    let _ = num; // redacted
                    if attr.starts_with("cname:") {
                        println!("a=ssrc:[redacted] {attr}");
                        continue;
                    }
                    if attr.starts_with("msid:") {
                        println!("a=ssrc:[redacted] msid:[redacted]");
                        continue;
                    }
                }
            }
            println!("a=ssrc:[redacted]");
            continue;
        }
        if t.starts_with("a=rtcp:") {
            println!("a=rtcp:[port]");
            continue;
        }
        if t.starts_with("a=rtpmap:")
            || t.starts_with("a=sendrecv")
            || t.starts_with("a=sendonly")
            || t.starts_with("a=recvonly")
            || t.starts_with("a=inactive")
            || t.starts_with("a=rtcp-mux")
            || t.starts_with("a=mid:")
            || t.starts_with("a=ptime:")
            || t.starts_with("a=maxptime:")
        {
            println!("{t}");
        }
    }
    println!("--- end SDP ---");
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

#[derive(Default)]
struct RtcpCounts {
    sr: usize,
    rr: usize,
    sdes: usize,
    bye: usize,
    other: usize,
    first_sr_printed: bool,
    first_sdes_printed: bool,
    first_bye_printed: bool,
}

fn observe(label: &str, pkt: &RtcpPacket, counts: &mut RtcpCounts) {
    match pkt {
        RtcpPacket::SenderReport(sr) => {
            counts.sr += 1;
            if !counts.first_sr_printed {
                counts.first_sr_printed = true;
                println!(
                    "{label} SenderReport (SSRC redacted): ntp_most={} ntp_least={}                      rtp_timestamp={} packet_count={} octet_count={} report_blocks={} compact_ntp={}",
                    sr.ntp_most,
                    sr.ntp_least,
                    sr.rtp_timestamp,
                    sr.packet_count,
                    sr.octet_count,
                    sr.report_blocks.len(),
                    sr.compact_ntp()
                );
            }
        }
        RtcpPacket::ReceiverReport(rr) => {
            counts.rr += 1;
            if let Some(b) = rr.report_blocks.first() {
                if counts.rr == 1 {
                    println!(
                        "{label} RR ReportBlock (SSRC redacted): fraction_lost={} packets_lost={}                          highest_sequence={} jitter={} LSR={} DLSR={}",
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
        RtcpPacket::SourceDescription(sdes) => {
            counts.sdes += 1;
            if !counts.first_sdes_printed {
                counts.first_sdes_printed = true;
                let item = sdes
                    .chunks
                    .first()
                    .and_then(|c| c.items.first())
                    .map(|i| (i.ty, i.text.as_str()))
                    .unwrap_or((0, ""));
                println!(
                    "{label} SourceDescription OBSERVED via subscribe_rtcp: item_ty={} text={}",
                    item.0, item.1
                );
            }
        }
        RtcpPacket::Goodbye(bye) => {
            counts.bye += 1;
            if !counts.first_bye_printed {
                counts.first_bye_printed = true;
                println!(
                    "{label} Goodbye OBSERVED via subscribe_rtcp: sources_len={} reason={:?}",
                    bye.sources.len(),
                    bye.reason.as_deref().unwrap_or("")
                );
            }
        }
        _ => {
            counts.other += 1;
            println!(
                "{label} other RTCP variant: {:?}",
                std::mem::discriminant(pkt)
            );
        }
    }
}

async fn drain_rtcp(
    label: &str,
    rx: &mut tokio::sync::broadcast::Receiver<RtcpPacket>,
    counts: &mut RtcpCounts,
    budget: Duration,
) {
    let deadline = Instant::now() + budget;
    while Instant::now() < deadline {
        tokio::select! {
            pkt = rx.recv() => {
                match pkt {
                    Ok(p) => observe(label, &p, counts),
                    Err(tokio::sync::broadcast::error::RecvError::Lagged(n)) => {
                        println!("{label} rtcp lagged {n}");
                    }
                    Err(tokio::sync::broadcast::error::RecvError::Closed) => break,
                }
            }
            _ = tokio::time::sleep(Duration::from_millis(50)) => {}
        }
    }
}

async fn lab() -> Result<()> {
    println!("=== CASE: sip() PCMU; SDP CNAME; SR clocks; probe SDES/BYE via subscribe_rtcp ===");
    let offerer = PeerConnection::new(sip_audio_config("lesson34-alice"));
    let answerer = PeerConnection::new(sip_audio_config("lesson34-bob"));

    // Fixed SSRCs for local reasoning; public logs redact the numbers.
    let (src_o, tr_o) = install_sender(&offerer, 0x34340001, "offer-stream", "lesson34-alice");
    let (src_a, tr_a) = install_sender(&answerer, 0x34340002, "answer-stream", "lesson34-bob");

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
    redact_sdp("offerer local", &offer.to_sdp_string());

    // Assert cname present in raw SDP before redaction (lab-only check).
    let offer_raw = offer.to_sdp_string();
    if !offer_raw.contains("cname:lesson34-alice") {
        bail!("FAIL: offer SDP missing cname:lesson34-alice");
    }
    if !offer_raw.lines().any(|l| l.starts_with("a=ssrc:") && l.contains("cname:")) {
        bail!("FAIL: offer missing a=ssrc:... cname:...");
    }
    println!("CHECK offer_has_a_ssrc_cname=true (ssrc value not printed)");

    answerer.set_remote_description(offer).await?;
    let _ = answerer.create_answer().await?;
    answerer.wait_for_gathering_complete().await;
    let answer = answerer.create_answer().await?;
    answerer.set_local_description(answer.clone())?;
    redact_sdp("answerer local", &answer.to_sdp_string());

    let answer_raw = answer.to_sdp_string();
    if !answer_raw.contains("cname:lesson34-bob") {
        bail!("FAIL: answer SDP missing cname:lesson34-bob");
    }
    println!("CHECK answer_has_a_ssrc_cname=true (ssrc value not printed)");

    offerer.set_remote_description(answer).await?;

    pump_pcmu(src_o, 350); // ~7s; first SR ~3s after send starts
    pump_pcmu(src_a, 350);

    let mut counts_o = RtcpCounts::default();
    let mut counts_a = RtcpCounts::default();

    // Collect SR/RR while media flows.
    let media_deadline = Instant::now() + Duration::from_secs(10);
    while Instant::now() < media_deadline {
        tokio::select! {
            pkt = rtcp_o.recv() => {
                match pkt {
                    Ok(p) => observe("offerer_rx", &p, &mut counts_o),
                    Err(tokio::sync::broadcast::error::RecvError::Lagged(n)) => {
                        println!("offerer_rx rtcp lagged {n}");
                    }
                    Err(_) => {}
                }
            }
            pkt = rtcp_a.recv() => {
                match pkt {
                    Ok(p) => observe("answerer_rx", &p, &mut counts_a),
                    Err(tokio::sync::broadcast::error::RecvError::Lagged(n)) => {
                        println!("answerer_rx rtcp lagged {n}");
                    }
                    Err(_) => {}
                }
            }
            _ = tokio::time::sleep(Duration::from_millis(50)) => {}
        }
        if counts_o.sr + counts_a.sr >= 2 {
            // keep a little longer for RR
            if Instant::now() + Duration::from_secs(2) >= media_deadline {
                break;
            }
        }
    }

    let ao = audio_o.load(Ordering::Relaxed);
    let aa = audio_a.load(Ordering::Relaxed);
    println!("audio_frames offerer_rx={ao} answerer_rx={aa}");
    println!(
        "before_close offerer_rx counts: sr={} rr={} sdes={} bye={} other={}",
        counts_o.sr, counts_o.rr, counts_o.sdes, counts_o.bye, counts_o.other
    );
    println!(
        "before_close answerer_rx counts: sr={} rr={} sdes={} bye={} other={}",
        counts_a.sr, counts_a.rr, counts_a.sdes, counts_a.bye, counts_a.other
    );

    if ao == 0 || aa == 0 {
        bail!("FAIL: expected bidirectional MediaSample::Audio");
    }
    if counts_o.sr + counts_a.sr == 0 {
        bail!("FAIL: no SenderReport via subscribe_rtcp");
    }

    // Close answerer; offerer keeps subscribe_rtcp open to probe BYE delivery.
    println!("ACTION: answerer.close() — stack should best-effort send RTCP BYE");
    answerer.close();

    drain_rtcp("offerer_rx_after_close", &mut rtcp_o, &mut counts_o, Duration::from_secs(2)).await;
    // answerer side may already be shutting down
    drain_rtcp("answerer_rx_after_close", &mut rtcp_a, &mut counts_a, Duration::from_millis(500)).await;

    println!(
        "after_close offerer_rx counts: sr={} rr={} sdes={} bye={} other={}",
        counts_o.sr, counts_o.rr, counts_o.sdes, counts_o.bye, counts_o.other
    );
    println!(
        "after_close answerer_rx counts: sr={} rr={} sdes={} bye={} other={}",
        counts_a.sr, counts_a.rr, counts_a.sdes, counts_a.bye, counts_a.other
    );

    let total_sdes = counts_o.sdes + counts_a.sdes;
    let total_bye = counts_o.bye + counts_a.bye;
    println!("subscribe_rtcp_seen_sdes={total_sdes}");
    println!("subscribe_rtcp_seen_bye={total_bye}");
    if total_sdes == 0 {
        println!(
            "NOTE: SourceDescription not delivered to subscribe_rtcp              (rtcp_targets_sender falls through to false for SDES;              compound SR+CNAME still sent on wire — peer_connection.rs ~7841-7846)."
        );
    }
    if total_bye == 0 {
        println!(
            "NOTE: Goodbye not delivered to subscribe_rtcp after close              (rtcp_targets_sender `_ => false` for BYE; send path is              peer_connection.rs 6627-6642 best-effort send_rtcp_sync).              No wire capture this run — BYE on wire not proven here."
        );
    }

    println!("PASS: SDP CNAME checked; SR clocks observed; SDES/BYE subscribe probe recorded");
    Ok(())
}

#[tokio::main]
async fn main() -> Result<()> {
    println!("lab_start JST-local={}", chrono_now());
    lab().await?;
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
