//! In-process sip()+enable_latching audio NAT lab for lesson 27.
//!
//! One rustrtc `PeerConnection` (the media-engine side) starts from
//! `RtcConfiguration::sip()` and then sets `enable_latching` (true or
//! false). Connectivity stays `Sdp`, keying stays `None`: the far end is
//! a raw UDP socket that sends plain PCMU RTP, not a phone and not a
//! SIP UA.
//!
//! The crafted offer SDP advertises a decoy / "private" port on `c=` /
//! `m=`. The stand-in then sends RTP from a different local port, as if
//! a NAT had rewritten the source. Pass means both sub-experiments
//! match the measured contrast:
//!
//! - `enable_latching = true`: after the NAT socket's RTP arrives,
//!   return RTP is received on that real source port, and the engine
//!   also receives `MediaSample::Audio`.
//! - `enable_latching = false`: return RTP stays on the SDP decoy
//!   port; the NAT socket times out.
//!
//! This is a teaching reference, not an official example, not a SIP UA,
//! and not a phone call.

use bytes::Bytes;
use rustrtc::config::{AudioCapability, MediaCapabilities};
use rustrtc::media::MediaStreamTrack;
use rustrtc::media::frame::{AudioFrame, MediaKind as TrackKind, MediaSample};
use rustrtc::media::track::sample_track;
use rustrtc::peer_connection::{RtpSender, RtpTransceiver};
use rustrtc::{
    MediaKind, PeerConnection, RtcConfiguration, RtpCodecParameters, SdpType, SessionDescription,
    TransceiverDirection,
};
use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;
use tokio::net::UdpSocket;

/// Stand-in peer SSRC placed in the crafted offer (`a=ssrc`) and in the
/// RTP the NAT socket sends. Printed as `[ssrc]`.
const PEER_SSRC: u32 = 1001;
/// Engine-side sender SSRC. Printed as `[ssrc]`.
const ENGINE_SSRC: u32 = 1002;
/// Consecutive PCMU frames the NAT socket sends (20 ms ptime). Default
/// probation is off (`probation_max_packets = None` → 0, first matching
/// RTP may latch immediately); sending several frames keeps the demo
/// robust if a budget is later enabled.
const NAT_RTP_FRAMES: u16 = 12;

fn pcmu_params() -> RtpCodecParameters {
    RtpCodecParameters {
        payload_type: 0,
        name: "PCMU".to_string(),
        clock_rate: 8000,
        channels: 1,
    }
}

/// Start from `sip()`, then set only `enable_latching`.
/// Add only what this program needs for in-process loopback.
/// Do not change `connectivity` or `keying`.
fn sip_latch_config(enable_latching: bool) -> RtcConfiguration {
    let mut config = RtcConfiguration::sip();
    // README recipe for a SIP peer: sip() is Connectivity::Sdp ×
    // Keying::None. This lab keeps that pair and only flips latching.
    // Default enable_latching is false even on sip() (config.rs).
    config.enable_latching = enable_latching;
    // bind and advertise 127.0.0.1. Empty bind_ips on a direct transport
    // uses the default-route address, which is machine-dependent.
    config.bind_ips = vec!["127.0.0.1".parse().expect("127.0.0.1")];
    // Advertise only PCMU PT 0. Default None is Opus+PCMU. Sender params
    // must match: RtpCodecParameters::default() is not an audio codec.
    config.media_capabilities = Some(MediaCapabilities {
        audio: vec![AudioCapability::pcmu()],
        video: vec![],
        application: None,
        image: vec![],
    });
    config
}

fn install_sender(transceiver: &Arc<RtpTransceiver>, ssrc: u32) -> rustrtc::media::track::SampleStreamSource {
    let (source, track, _) = sample_track(TrackKind::Audio, 100);
    let sender = RtpSender::builder(track, ssrc)
        .stream_id("rtp-latching".to_string())
        .params(pcmu_params())
        .build();
    transceiver.set_sender(Some(sender));
    source
}

fn has_line_prefix(sdp: &str, prefix: &str) -> bool {
    sdp.lines().any(|line| line.starts_with(prefix))
}

fn m_protocols(sdp: &str) -> Vec<String> {
    sdp.lines()
        .filter(|line| line.starts_with("m="))
        .filter_map(|line| line.split_whitespace().nth(2).map(str::to_string))
        .collect()
}

fn media_port(sdp: &str) -> Option<u16> {
    sdp.lines()
        .find(|line| line.starts_with("m="))
        .and_then(|line| line.split_whitespace().nth(1))
        .and_then(|p| p.parse().ok())
}

fn redact_crypto_line(line: &str) -> String {
    if let Some(idx) = line.find("inline:") {
        let prefix = &line[..idx + "inline:".len()];
        let after = &line[idx + "inline:".len()..];
        let suffix = after.find('|').map(|i| &after[i..]).unwrap_or("");
        format!("{prefix}<redacted>{suffix}")
    } else if line.starts_with("a=crypto:") {
        "a=crypto:<redacted>".to_string()
    } else {
        line.to_string()
    }
}

fn redact_line(line: &str) -> String {
    if let Some(rest) = line.strip_prefix("m=") {
        let parts: Vec<&str> = rest.split_whitespace().collect();
        if parts.len() >= 3 {
            let formats = parts[3..].join(" ");
            return format!("m={} [port] {} {}", parts[0], parts[2], formats);
        }
    }
    if let Some(rest) = line.strip_prefix("c=") {
        let parts: Vec<&str> = rest.split_whitespace().collect();
        if parts.len() >= 3 {
            return format!("c={} {} [addr]", parts[0], parts[1]);
        }
    }
    if let Some(rest) = line.strip_prefix("o=") {
        let parts: Vec<&str> = rest.split_whitespace().collect();
        if parts.len() >= 6 {
            return format!(
                "o={} [sess] [vers] {} {} [addr]",
                parts[0], parts[3], parts[4]
            );
        }
    }
    if let Some(rest) = line.strip_prefix("a=rtcp:") {
        let parts: Vec<&str> = rest.split_whitespace().collect();
        if !parts.is_empty() {
            let mut out = String::from("a=rtcp:[rtcp-port]");
            if parts.len() >= 4 {
                out.push_str(&format!(" {} {} [addr]", parts[1], parts[2]));
            }
            return out;
        }
    }
    if let Some(rest) = line.strip_prefix("a=ssrc:") {
        let mut bits = rest.splitn(2, ' ');
        let _ = bits.next();
        let tail = bits.next().unwrap_or("");
        let tail = if let Some(rest) = tail.strip_prefix("cname:rustrtc-cname-") {
            let _ = rest;
            "cname:rustrtc-cname-[ssrc]"
        } else if tail.starts_with("cname:") {
            "cname:[cname]"
        } else {
            tail
        };
        return format!("a=ssrc:[ssrc] {tail}");
    }
    if line.starts_with("a=crypto:") {
        return redact_crypto_line(line);
    }
    if line.starts_with("a=fingerprint:") {
        return "a=fingerprint:[redacted]".to_string();
    }
    if line.starts_with("a=ice-ufrag:") {
        return "a=ice-ufrag:[redacted]".to_string();
    }
    if line.starts_with("a=ice-pwd:") {
        return "a=ice-pwd:[redacted]".to_string();
    }
    line.to_string()
}

fn redact_sdp(sdp: &str) -> String {
    sdp.lines()
        .map(|line| {
            if line.starts_with("o=")
                || line.starts_with("c=")
                || line.starts_with("m=")
                || line.starts_with("a=rtcp:")
                || line.starts_with("a=ssrc:")
                || line.starts_with("a=crypto:")
                || line.starts_with("a=fingerprint:")
                || line.starts_with("a=ice-ufrag:")
                || line.starts_with("a=ice-pwd:")
            {
                redact_line(line)
            } else {
                line.to_string()
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn print_sdp_evidence(label: &str, sdp: &str) {
    println!("==== SDP evidence ({label}, redacted field list) ====");
    println!("m_protocols={:?}", m_protocols(sdp));
    println!("has_RTP/AVP={}", sdp.contains("RTP/AVP"));
    println!("has_RTP/SAVP={}", sdp.contains("RTP/SAVP"));
    println!("has_UDP/TLS/RTP/SAVPF={}", sdp.contains("UDP/TLS/RTP/SAVPF"));
    println!("has_a=crypto={}", has_line_prefix(sdp, "a=crypto:"));
    println!("has_a=fingerprint={}", has_line_prefix(sdp, "a=fingerprint:"));
    println!("has_a=ice-ufrag={}", has_line_prefix(sdp, "a=ice-ufrag:"));
    println!("has_a=ice-pwd={}", has_line_prefix(sdp, "a=ice-pwd:"));
    println!(
        "has_a=ice-lite={}",
        sdp.lines().any(|l| l.trim() == "a=ice-lite")
    );
    println!("has_a=candidate={}", has_line_prefix(sdp, "a=candidate:"));
    println!("has_a=setup={}", has_line_prefix(sdp, "a=setup:"));
    for line in sdp.lines() {
        if line.starts_with("m=")
            || line.starts_with("a=rtpmap:")
            || line.starts_with("a=fmtp:")
            || line.starts_with("a=sendrecv")
            || line.starts_with("a=rtcp")
            || line.starts_with("a=ptime")
            || line.starts_with("a=crypto:")
            || line.starts_with("a=ssrc:")
        {
            println!("LINE {}", redact_line(line));
        }
    }
}

fn assert_plain_rtp(label: &str, sdp: &str) {
    let protos = m_protocols(sdp);
    assert!(
        protos.iter().all(|p| p == "RTP/AVP"),
        "{label}: expected RTP/AVP (Keying::None), got {protos:?}"
    );
    assert!(
        !has_line_prefix(sdp, "a=crypto:"),
        "{label}: unexpected a=crypto on the plain-RTP path"
    );
    assert!(
        !has_line_prefix(sdp, "a=fingerprint:"),
        "{label}: unexpected a=fingerprint"
    );
    assert!(
        !has_line_prefix(sdp, "a=ice-ufrag:")
            && !has_line_prefix(sdp, "a=ice-pwd:")
            && !sdp.lines().any(|l| l.trim() == "a=ice-lite")
            && !has_line_prefix(sdp, "a=candidate:"),
        "{label}: unexpected ICE attributes"
    );
}

/// Crafted offer: advertises the decoy port, not the NAT socket.
/// This is not an INVITE and not a phone.
fn crafted_offer_sdp(decoy_port: u16) -> String {
    format!(
        "v=0\r\n\
         o=- 1 1 IN IP4 127.0.0.1\r\n\
         s=-\r\n\
         c=IN IP4 127.0.0.1\r\n\
         t=0 0\r\n\
         m=audio {decoy_port} RTP/AVP 0\r\n\
         a=rtpmap:0 PCMU/8000\r\n\
         a=sendrecv\r\n\
         a=rtcp-mux\r\n\
         a=ssrc:{PEER_SSRC} cname:nat-placeholder\r\n"
    )
}

async fn answer_from_offer_sdp(answerer: &PeerConnection, offer_sdp: &str) -> String {
    answerer
        .set_remote_description(
            SessionDescription::parse(SdpType::Offer, offer_sdp).expect("parse offer"),
        )
        .await
        .expect("set_remote offer");
    let _ = answerer.create_answer().await.expect("answer gather");
    answerer.wait_for_gathering_complete().await;
    let answer = answerer.create_answer().await.expect("create_answer");
    answerer
        .set_local_description(answer.clone())
        .expect("set_local answer");
    answer.to_sdp_string()
}

fn is_rtp(buf: &[u8], len: usize) -> bool {
    len >= 12 && (buf[0] & 0xC0) == 0x80
}

/// Wait up to `timeout` for one RTP datagram. Addresses are never printed.
async fn recv_rtp(sock: &UdpSocket, timeout: Duration) -> bool {
    let mut buf = [0u8; 1500];
    let deadline = tokio::time::Instant::now() + timeout;
    loop {
        let remaining = deadline.saturating_duration_since(tokio::time::Instant::now());
        if remaining.is_zero() {
            return false;
        }
        match tokio::time::timeout(remaining, sock.recv_from(&mut buf)).await {
            Ok(Ok((len, _src))) if is_rtp(&buf, len) => return true,
            Ok(Ok(_)) => continue,
            Ok(Err(_)) | Err(_) => return false,
        }
    }
}

fn make_pcmu_rtp(seq: u16, ts: u32, ssrc: u32) -> Vec<u8> {
    let mut pkt = vec![0u8; 12 + 160];
    pkt[0] = 0x80;
    pkt[1] = 0; // PT 0, marker off
    pkt[2..4].copy_from_slice(&seq.to_be_bytes());
    pkt[4..8].copy_from_slice(&ts.to_be_bytes());
    pkt[8..12].copy_from_slice(&ssrc.to_be_bytes());
    for b in &mut pkt[12..] {
        *b = 0xFF; // μ-law silence
    }
    pkt
}

fn print_audio_sample(label: &str, sample: &AudioFrame) {
    println!(
        "{label}=MediaSample::Audio bytes={} clock_rate={}",
        sample.data.len(),
        sample.clock_rate
    );
}

struct ExperimentOutcome {
    enable_latching: bool,
    connected: bool,
    return_at_sdp_port_before_nat_rtp: bool,
    nat_rtp_sent: u16,
    return_at_nat_port: bool,
    return_at_sdp_port_after_nat_rtp: bool,
    media_sample: Option<AudioFrame>,
}

impl ExperimentOutcome {
    fn expected_ok(&self) -> bool {
        if !self.connected || !self.return_at_sdp_port_before_nat_rtp || self.nat_rtp_sent == 0 {
            return false;
        }
        if self.enable_latching {
            self.return_at_nat_port && self.media_sample.is_some()
        } else {
            !self.return_at_nat_port && self.return_at_sdp_port_after_nat_rtp
        }
    }

    fn print(&self) {
        let flag = self.enable_latching;
        println!("==== result enable_latching={flag} ====");
        println!("engine=Connected={}", self.connected);
        println!(
            "return_rtp_at_sdp_port_before_nat_rtp={}",
            self.return_at_sdp_port_before_nat_rtp
        );
        println!("nat_rtp_sent={}", self.nat_rtp_sent);
        println!("return_rtp_at_nat_port={}", self.return_at_nat_port);
        println!(
            "return_rtp_at_sdp_port_after_nat_rtp={}",
            self.return_at_sdp_port_after_nat_rtp
        );
        match &self.media_sample {
            Some(frame) => print_audio_sample("engine_received", frame),
            None => println!("engine_received=none"),
        }
        if self.expected_ok() {
            if flag {
                println!(
                    "PASS enable_latching=true: return RTP followed the real NAT source; engine got MediaSample::Audio"
                );
            } else {
                println!(
                    "PASS enable_latching=false: return RTP stayed on the SDP decoy port; NAT port timed out"
                );
            }
        } else {
            println!("FAIL enable_latching={flag}: contrast did not match the expected path");
        }
    }
}

async fn run_experiment(enable_latching: bool) -> ExperimentOutcome {
    println!("==== experiment enable_latching={enable_latching} ====");

    let decoy = UdpSocket::bind("127.0.0.1:0")
        .await
        .expect("bind decoy (SDP-advertised) socket");
    let nat = UdpSocket::bind("127.0.0.1:0")
        .await
        .expect("bind NAT-mapped stand-in socket");
    let decoy_addr = decoy.local_addr().expect("decoy local_addr");
    let _nat_addr = nat.local_addr().expect("nat local_addr");
    // Never print the real ports. Only note that they differ.
    println!("sockets=decoy(SDP port) and nat(real source) bound on [addr]; ports differ");

    let engine = PeerConnection::new(sip_latch_config(enable_latching));
    engine.add_transceiver(MediaKind::Audio, TransceiverDirection::SendRecv);

    let offer_sdp = crafted_offer_sdp(decoy_addr.port());
    let answer_sdp = answer_from_offer_sdp(&engine, &offer_sdp).await;

    if let Ok(path) = std::env::var("RUSTRTC_0027_UNREDACTED") {
        let body = format!(
            "==== UNREDACTED enable_latching={enable_latching} OFFER ====\n{offer_sdp}\n==== UNREDACTED enable_latching={enable_latching} ANSWER ====\n{answer_sdp}\n"
        );
        // Append so both experiments land in the same private file.
        use std::io::Write;
        let mut f = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&path)
            .expect("open unredacted path");
        f.write_all(body.as_bytes()).expect("write unredacted sdp");
        println!("wrote_unredacted={path}");
    }

    println!("==== redacted offer ====\n{}", redact_sdp(&offer_sdp));
    println!("==== redacted answer ====\n{}", redact_sdp(&answer_sdp));
    print_sdp_evidence("offer", &offer_sdp);
    print_sdp_evidence("answer", &answer_sdp);
    assert_plain_rtp("offer", &offer_sdp);
    assert_plain_rtp("answer", &answer_sdp);

    let engine_port = media_port(&answer_sdp).expect("answer m= port");
    let engine_addr = SocketAddr::from(([127, 0, 0, 1], engine_port));

    let connected = tokio::time::timeout(Duration::from_secs(10), engine.wait_for_connected())
        .await
        .is_ok();
    println!("engine_connected={connected}");

    let transceivers = engine.get_transceivers();
    assert_eq!(transceivers.len(), 1, "expected one audio transceiver");
    let source = install_sender(&transceivers[0], ENGINE_SSRC);
    let track = transceivers[0]
        .receiver()
        .expect("receiver present after negotiation")
        .track();

    let sample_task = tokio::spawn(async move {
        match tokio::time::timeout(Duration::from_secs(8), track.recv()).await {
            Ok(Ok(MediaSample::Audio(frame))) => Some(frame),
            _ => None,
        }
    });

    let pump = tokio::spawn(async move {
        for n in 0u32.. {
            let frame = AudioFrame {
                rtp_timestamp: n.wrapping_mul(160),
                clock_rate: 8000,
                data: Bytes::from_static(&[0xAA; 160]),
                ..AudioFrame::default()
            };
            if source.send(MediaSample::Audio(frame)).is_err() {
                break;
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    });

    // Phase A: before the NAT socket speaks, return RTP must hit the
    // SDP-advertised decoy port. This is the "why latching is needed"
    // baseline for both flags.
    let return_at_sdp_port_before_nat_rtp = recv_rtp(&decoy, Duration::from_secs(5)).await;
    println!("return_rtp_at_sdp_port_before_nat_rtp={return_at_sdp_port_before_nat_rtp}");

    // Phase B: the stand-in sends PCMU RTP from the real (NAT) port.
    // Sequence numbers are consecutive so probation (if enabled) can win.
    for i in 0..NAT_RTP_FRAMES {
        let pkt = make_pcmu_rtp(i.wrapping_add(1), u32::from(i) * 160, PEER_SSRC);
        nat.send_to(&pkt, engine_addr)
            .await
            .expect("NAT socket send RTP");
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    println!("nat_rtp_sent={NAT_RTP_FRAMES} (PCMU PT 0, consecutive seq, from NAT port)");

    // Phase C: where does return RTP go now?
    let return_at_nat_port = recv_rtp(&nat, Duration::from_secs(2)).await;
    let return_at_sdp_port_after_nat_rtp = recv_rtp(&decoy, Duration::from_secs(2)).await;
    println!("return_rtp_at_nat_port={return_at_nat_port}");
    println!("return_rtp_at_sdp_port_after_nat_rtp={return_at_sdp_port_after_nat_rtp}");

    let media_sample = sample_task.await.ok().flatten();
    pump.abort();
    engine.close();

    ExperimentOutcome {
        enable_latching,
        connected,
        return_at_sdp_port_before_nat_rtp,
        nat_rtp_sent: NAT_RTP_FRAMES,
        return_at_nat_port,
        return_at_sdp_port_after_nat_rtp,
        media_sample,
    }
}

#[tokio::main]
async fn main() {
    println!("lesson=0027-rtp-latching");
    println!(
        "kind=teaching-reference (not an official example, not a phone, not a SIP UA)"
    );
    println!(
        "start=RtcConfiguration::sip() then only enable_latching=true|false (Connectivity::Sdp, Keying::None unchanged)"
    );
    println!("additions=bind_ips=127.0.0.1; media_capabilities=PCMU only; explicit non-zero SSRC");
    println!(
        "far_end=in-process UDP socket stand-in (not a phone); offer SDP advertises a decoy port"
    );
    println!("rfc=RFC 4961 Symmetric RTP / Symmetric RTCP; RFC 3264 §3 offer/answer; RFC 3550 §3 SSRC");

    // Fresh unredacted file for this process, if requested.
    if let Ok(path) = std::env::var("RUSTRTC_0027_UNREDACTED") {
        let _ = std::fs::write(&path, "");
    }

    let with_latch = run_experiment(true).await;
    with_latch.print();
    let without_latch = run_experiment(false).await;
    without_latch.print();

    if with_latch.expected_ok() && without_latch.expected_ok() {
        println!(
            "PASS: enable_latching=true return path followed the NAT source; enable_latching=false stayed on the SDP port"
        );
    } else {
        panic!(
            "FAIL: expected contrast was not observed (true ok={}, false ok={})",
            with_latch.expected_ok(),
            without_latch.expected_ok()
        );
    }
}
