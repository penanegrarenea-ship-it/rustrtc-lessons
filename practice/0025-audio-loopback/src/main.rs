//! In-process sip() audio loopback for lesson 25.
//!
//! Two PeerConnections in one process, both starting from
//! `RtcConfiguration::sip()` (Connectivity::Sdp × Keying::None). Audio only.
//! Pass means: offer/answer, both Connected, then a sent `AudioFrame` arrives
//! as `MediaSample::Audio`. Connected-only or SDP-only is not a pass.
//!
//! This is a teaching reference, not an official example and not a phone call.

use bytes::Bytes;
use rustrtc::config::{AudioCapability, MediaCapabilities};
use rustrtc::media::MediaStreamTrack;
use rustrtc::media::frame::{AudioFrame, MediaKind as TrackKind, MediaSample};
use rustrtc::media::track::{sample_track, SampleStreamSource};
use rustrtc::peer_connection::{RtpSender, RtpTransceiver};
use rustrtc::{
    MediaKind, PeerConnection, RtcConfiguration, RtpCodecParameters, SdpType, SessionDescription,
    TransceiverDirection,
};
use std::sync::Arc;
use std::time::Duration;

/// PCMU / G.711 μ-law, PT 0, 8000 Hz, one channel — matches official `call()`
/// sender params in tests/connectivity_keying.rs.
fn pcmu_params() -> RtpCodecParameters {
    RtpCodecParameters {
        payload_type: 0,
        name: "PCMU".to_string(),
        clock_rate: 8000,
        channels: 1,
    }
}

/// Start from `sip()`. Add only what this program proves it needs for
/// in-process loopback. Do not change `connectivity` or `keying`.
fn loopback_config() -> RtcConfiguration {
    let mut config = RtcConfiguration::sip();
    // Addition 1: bind and advertise 127.0.0.1. `sip()` leaves `bind_ips`
    // empty; a direct transport then uses the default-route address, which is
    // not loopback and is machine-dependent. An explicit loopback bind does
    // not require ICE or `ice_include_loopback_candidates`.
    config.bind_ips = vec!["127.0.0.1".parse().expect("127.0.0.1")];
    // Addition 2: advertise only PCMU PT 0, and leave video / data channel
    // off. Default `media_capabilities: None` uses the built-in set:
    // Opus + PCMU (not PCMA). Official `call()` also overrides to PCMU.
    // Sender params below must match this, because `RtpCodecParameters::default()`
    // is an empty name, PT 96, clock 90000 — not an audio codec.
    config.media_capabilities = Some(MediaCapabilities {
        audio: vec![AudioCapability::pcmu()],
        video: vec![],
        application: None,
        image: vec![],
    });
    config
}

fn install_sender(transceiver: &Arc<RtpTransceiver>, ssrc: u32) -> SampleStreamSource {
    // Addition 3: an explicit non-zero SSRC. `add_transceiver` initializes
    // the receiver SSRC to 0 (peer_connection.rs). Do not copy
    // examples/rtp_track_event.rs: at this pin it asserts a provisional
    // range and fails with SSRC 0. Official `install_sender` also passes
    // an explicit SSRC into `RtpSender::builder`.
    let (source, track, _) = sample_track(TrackKind::Audio, 100);
    let sender = RtpSender::builder(track, ssrc)
        .stream_id("loopback-audio".to_string())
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
    println!("has_a=ice-lite={}", sdp.lines().any(|l| l.trim() == "a=ice-lite"));
    println!("has_a=candidate={}", has_line_prefix(sdp, "a=candidate:"));
    println!("has_a=setup={}", has_line_prefix(sdp, "a=setup:"));
    for line in sdp.lines() {
        if line.starts_with("m=")
            || line.starts_with("a=rtpmap:")
            || line.starts_with("a=fmtp:")
            || line.starts_with("a=sendrecv")
            || line.starts_with("a=rtcp")
            || line.starts_with("a=ptime")
        {
            println!("LINE {}", redact_line(line));
        }
    }
}

fn redact_line(line: &str) -> String {
    // Replace addresses, ports, and SSRC values. Keep protocol, pt, rtpmap.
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
            {
                redact_line(line)
            } else {
                line.to_string()
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn assert_plain_rtp(label: &str, sdp: &str) {
    let protos = m_protocols(sdp);
    assert!(
        protos.iter().all(|p| p == "RTP/AVP"),
        "{label}: expected RTP/AVP, got {protos:?}"
    );
    assert!(!has_line_prefix(sdp, "a=crypto:"), "{label}: unexpected a=crypto");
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

async fn negotiate(offerer: &PeerConnection, answerer: &PeerConnection) -> (String, String) {
    let _ = offerer.create_offer().await.expect("offer gather");
    offerer.wait_for_gathering_complete().await;
    let offer = offerer.create_offer().await.expect("create_offer");
    offerer
        .set_local_description(offer.clone())
        .expect("set_local offer");
    let offer_sdp = offer.to_sdp_string();

    answerer
        .set_remote_description(SessionDescription::parse(SdpType::Offer, &offer_sdp).expect("parse offer"))
        .await
        .expect("set_remote offer");
    let _ = answerer.create_answer().await.expect("answer gather");
    answerer.wait_for_gathering_complete().await;
    let answer = answerer.create_answer().await.expect("create_answer");
    answerer
        .set_local_description(answer.clone())
        .expect("set_local answer");
    let answer_sdp = answer.to_sdp_string();

    offerer
        .set_remote_description(
            SessionDescription::parse(SdpType::Answer, &answer_sdp).expect("parse answer"),
        )
        .await
        .expect("set_remote answer");
    (offer_sdp, answer_sdp)
}

async fn first_audio_arrives(source: SampleStreamSource, transceiver: &Arc<RtpTransceiver>) -> Option<AudioFrame> {
    let track = transceiver
        .receiver()
        .expect("receiver present after negotiation")
        .track();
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
    let received = tokio::time::timeout(Duration::from_secs(5), track.recv()).await;
    pump.abort();
    match received {
        Ok(Ok(MediaSample::Audio(frame))) => Some(frame),
        other => {
            eprintln!("recv result: {other:?}");
            None
        }
    }
}

#[tokio::main]
async fn main() {
    println!("lesson=0025-audio-loopback");
    println!("kind=teaching-reference (not an official example, not a phone call)");
    println!("start=RtcConfiguration::sip() (Connectivity::Sdp x Keying::None)");
    println!("additions=bind_ips=127.0.0.1; media_capabilities=PCMU only; explicit non-zero SSRC");

    let offerer = PeerConnection::new(loopback_config());
    let answerer = PeerConnection::new(loopback_config());
    offerer.add_transceiver(MediaKind::Audio, TransceiverDirection::SendRecv);
    answerer.add_transceiver(MediaKind::Audio, TransceiverDirection::SendRecv);

    let (offer_sdp, answer_sdp) = negotiate(&offerer, &answerer).await;
    if let Ok(path) = std::env::var("RUSTRTC_0025_UNREDACTED") {
        let body = format!("==== UNREDACTED OFFER ====\n{offer_sdp}\n==== UNREDACTED ANSWER ====\n{answer_sdp}\n");
        std::fs::write(&path, body).expect("write unredacted sdp");
        println!("wrote_unredacted={path}");
    }
    println!("==== redacted offer ====\n{}", redact_sdp(&offer_sdp));
    println!("==== redacted answer ====\n{}", redact_sdp(&answer_sdp));
    print_sdp_evidence("offer", &offer_sdp);
    print_sdp_evidence("answer", &answer_sdp);
    assert_plain_rtp("offer", &offer_sdp);
    assert_plain_rtp("answer", &answer_sdp);

    tokio::time::timeout(Duration::from_secs(10), async {
        tokio::try_join!(offerer.wait_for_connected(), answerer.wait_for_connected())
    })
    .await
    .expect("timeout waiting for Connected")
    .expect("Connected");
    println!("both_peers=Connected");

    let t_off = offerer.get_transceivers();
    let t_ans = answerer.get_transceivers();
    assert_eq!(t_off.len(), 1, "expected one audio transceiver on offerer");
    assert_eq!(t_ans.len(), 1, "expected one audio transceiver on answerer");

    // Official install_sender uses distinct non-zero SSRCs on each side.
    let source = install_sender(&t_off[0], 1001);
    let sample = first_audio_arrives(source, &t_ans[0])
        .await
        .expect("MediaSample::Audio did not arrive within 5s");
    println!(
        "first_audio_sample=MediaSample::Audio bytes={} clock_rate={} rtp_timestamp={}",
        sample.data.len(),
        sample.clock_rate,
        sample.rtp_timestamp
    );
    println!("PASS: first audio sample arrived");

    offerer.close();
    answerer.close();
}
