//! Two-process sip() audio mini for lesson 30.
//!
//! One binary, two roles (`--role offer|answer`). SDP is exchanged via files
//! in `--dir` (offer.sdp / answer.sdp). Both peers start from
//! `RtcConfiguration::sip()` (Connectivity::Sdp × Keying::None). Audio only.
//!
//! Pass (observed on the teaching Linux box): negotiation completes on both
//! sides; at least one side receives `MediaSample::Audio`; each role prints
//! a redacted local SDP evidence block (m=/c=, direction, no ice-ufrag, no
//! crypto/fingerprint). Connected-only or SDP-only is not a pass.
//!
//! Teaching reference — not an official example, not a SIP UA, not a phone.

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
use std::path::{Path, PathBuf};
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

/// Start from `sip()`. Add only what this program proves it needs.
/// Do not change `connectivity` or `keying` on the main path.
fn sip_audio_config() -> RtcConfiguration {
    let mut config = RtcConfiguration::sip();
    // Addition 1: bind and advertise 127.0.0.1 for same-host file exchange.
    config.bind_ips = vec!["127.0.0.1".parse().expect("127.0.0.1")];
    // Addition 2: PCMU only; no video / data channel.
    config.media_capabilities = Some(MediaCapabilities {
        audio: vec![AudioCapability::pcmu()],
        video: vec![],
        application: None,
        image: vec![],
    });
    config
}

fn install_sender(transceiver: &Arc<RtpTransceiver>, ssrc: u32, stream_id: &str) -> SampleStreamSource {
    let (source, track, _) = sample_track(TrackKind::Audio, 100);
    let sender = RtpSender::builder(track, ssrc)
        .stream_id(stream_id.to_string())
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

fn direction_attrs(sdp: &str) -> Vec<String> {
    sdp.lines()
        .filter(|line| {
            matches!(
                line.trim(),
                "a=sendrecv" | "a=sendonly" | "a=recvonly" | "a=inactive"
            )
        })
        .map(|l| l.trim().to_string())
        .collect()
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
        let tail = if tail.starts_with("cname:rustrtc-cname-") {
            "cname:rustrtc-cname-[ssrc]"
        } else if tail.starts_with("cname:") {
            "cname:[cname]"
        } else {
            tail
        };
        return format!("a=ssrc:[ssrc] {tail}");
    }
    if line.starts_with("a=crypto:") {
        if let Some(idx) = line.find("inline:") {
            let prefix = &line[..idx + "inline:".len()];
            let after = &line[idx + "inline:".len()..];
            let suffix = after.find('|').map(|i| &after[i..]).unwrap_or("");
            return format!("{prefix}<redacted>{suffix}");
        }
        return "a=crypto:<redacted>".to_string();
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
    println!("==== SDP evidence ({label}, redacted) ====");
    println!("m_protocols={:?}", m_protocols(sdp));
    println!("directions={:?}", direction_attrs(sdp));
    println!("has_RTP/AVP={}", sdp.contains("RTP/AVP"));
    println!("has_RTP/SAVP={}", sdp.contains("RTP/SAVP"));
    println!("has_a=crypto={}", has_line_prefix(sdp, "a=crypto:"));
    println!("has_a=fingerprint={}", has_line_prefix(sdp, "a=fingerprint:"));
    println!("has_a=ice-ufrag={}", has_line_prefix(sdp, "a=ice-ufrag:"));
    println!("has_a=ice-pwd={}", has_line_prefix(sdp, "a=ice-pwd:"));
    println!("has_a=ice-lite={}", sdp.lines().any(|l| l.trim() == "a=ice-lite"));
    println!("has_a=candidate={}", has_line_prefix(sdp, "a=candidate:"));
    for line in sdp.lines() {
        if line.starts_with("m=")
            || line.starts_with("c=")
            || line.starts_with("a=rtpmap:")
            || line.starts_with("a=fmtp:")
            || matches!(
                line.trim(),
                "a=sendrecv" | "a=sendonly" | "a=recvonly" | "a=inactive"
            )
            || line.starts_with("a=rtcp")
            || line.starts_with("a=ptime")
        {
            println!("LINE {}", redact_line(line));
        }
    }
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

fn parse_args() -> (String, PathBuf) {
    let mut role = None;
    let mut dir = None;
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        match a.as_str() {
            "--role" => role = args.next(),
            "--dir" => dir = args.next().map(PathBuf::from),
            other => panic!("unknown arg: {other} (want --role offer|answer --dir <path>)"),
        }
    }
    let role = role.expect("missing --role offer|answer");
    assert!(
        role == "offer" || role == "answer",
        "--role must be offer or answer"
    );
    let dir = dir.expect("missing --dir <exchange-dir>");
    (role, dir)
}

async fn wait_for_file(path: &Path, timeout: Duration) -> String {
    let start = Instant::now();
    loop {
        if path.exists() {
            // Wait until the writer finishes (non-empty + stable size briefly).
            let mut last_len = None;
            for _ in 0..20 {
                let meta = tokio::fs::metadata(path).await.expect("metadata");
                let len = meta.len();
                if len > 0 && last_len == Some(len) {
                    return tokio::fs::read_to_string(path).await.expect("read sdp");
                }
                last_len = Some(len);
                tokio::time::sleep(Duration::from_millis(50)).await;
            }
            return tokio::fs::read_to_string(path).await.expect("read sdp");
        }
        if start.elapsed() > timeout {
            panic!("timeout waiting for {}", path.display());
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
}

async fn write_file_atomic(path: &Path, body: &str) {
    if let Some(parent) = path.parent() {
        tokio::fs::create_dir_all(parent).await.ok();
    }
    let tmp = path.with_extension("tmp");
    tokio::fs::write(&tmp, body).await.expect("write tmp");
    tokio::fs::rename(&tmp, path).await.expect("rename sdp");
}

async fn first_audio_arrives(
    source: SampleStreamSource,
    transceiver: &Arc<RtpTransceiver>,
) -> Option<AudioFrame> {
    let track = transceiver
        .receiver()
        .expect("receiver present after negotiation")
        .track();
    // Keep the egress pump alive after the first receive so the peer process
    // still has packets to latch. Aborting immediately starves the other role.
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
    let received = tokio::time::timeout(Duration::from_secs(8), track.recv()).await;
    // Continue sending briefly so the peer's recv can complete.
    tokio::time::sleep(Duration::from_secs(2)).await;
    pump.abort();
    match received {
        Ok(Ok(MediaSample::Audio(frame))) => Some(frame),
        other => {
            eprintln!("recv result: {other:?}");
            None
        }
    }
}

async fn run_offer(dir: &Path) {
    let offer_path = dir.join("offer.sdp");
    let answer_path = dir.join("answer.sdp");
    // Fresh exchange directory contents for this role's expected files.
    let _ = tokio::fs::remove_file(&offer_path).await;
    let _ = tokio::fs::remove_file(&answer_path).await;
    tokio::fs::create_dir_all(dir).await.expect("mkdir exchange");

    let pc = PeerConnection::new(sip_audio_config());
    pc.add_transceiver(MediaKind::Audio, TransceiverDirection::SendRecv);

    let _ = pc.create_offer().await.expect("offer gather");
    pc.wait_for_gathering_complete().await;
    let offer = pc.create_offer().await.expect("create_offer");
    pc.set_local_description(offer.clone())
        .expect("set_local offer");
    let offer_sdp = offer.to_sdp_string();
    assert_plain_rtp("local-offer", &offer_sdp);
    println!("==== redacted local offer ====\n{}", redact_sdp(&offer_sdp));
    print_sdp_evidence("local-offer", &offer_sdp);
    write_file_atomic(&offer_path, &offer_sdp).await;
    println!("wrote={}", offer_path.display());

    let answer_sdp = wait_for_file(&answer_path, Duration::from_secs(30)).await;
    println!("read={}", answer_path.display());
    assert_plain_rtp("remote-answer", &answer_sdp);
    println!(
        "==== redacted remote answer ====\n{}",
        redact_sdp(&answer_sdp)
    );
    print_sdp_evidence("remote-answer", &answer_sdp);

    pc.set_remote_description(
        SessionDescription::parse(SdpType::Answer, &answer_sdp).expect("parse answer"),
    )
    .await
    .expect("set_remote answer");

    tokio::time::timeout(Duration::from_secs(10), pc.wait_for_connected())
        .await
        .expect("timeout Connected")
        .expect("Connected");
    println!("role=offer peer=Connected");

    let t = pc.get_transceivers();
    assert_eq!(t.len(), 1, "expected one audio transceiver");
    let source = install_sender(&t[0], 3001, "sip-audio-mini-offer");
    let sample = first_audio_arrives(source, &t[0])
        .await
        .expect("MediaSample::Audio did not arrive on offer within 8s");
    println!(
        "first_audio_sample=MediaSample::Audio bytes={} clock_rate={} rtp_timestamp={}",
        sample.data.len(),
        sample.clock_rate,
        sample.rtp_timestamp
    );
    println!("PASS: offer role negotiated + MediaSample::Audio");
    // Leave a done marker so the answer side can exit after its own receive.
    write_file_atomic(&dir.join("offer.done"), "ok\n").await;
    // Keep the process briefly so late packets can still land on answer.
    tokio::time::sleep(Duration::from_millis(500)).await;
    pc.close();
}

async fn run_answer(dir: &Path) {
    let offer_path = dir.join("offer.sdp");
    let answer_path = dir.join("answer.sdp");
    tokio::fs::create_dir_all(dir).await.expect("mkdir exchange");

    let offer_sdp = wait_for_file(&offer_path, Duration::from_secs(30)).await;
    println!("read={}", offer_path.display());
    assert_plain_rtp("remote-offer", &offer_sdp);
    println!(
        "==== redacted remote offer ====\n{}",
        redact_sdp(&offer_sdp)
    );
    print_sdp_evidence("remote-offer", &offer_sdp);

    let pc = PeerConnection::new(sip_audio_config());
    pc.add_transceiver(MediaKind::Audio, TransceiverDirection::SendRecv);
    pc.set_remote_description(
        SessionDescription::parse(SdpType::Offer, &offer_sdp).expect("parse offer"),
    )
    .await
    .expect("set_remote offer");

    let _ = pc.create_answer().await.expect("answer gather");
    pc.wait_for_gathering_complete().await;
    let answer = pc.create_answer().await.expect("create_answer");
    pc.set_local_description(answer.clone())
        .expect("set_local answer");
    let answer_sdp = answer.to_sdp_string();
    assert_plain_rtp("local-answer", &answer_sdp);
    println!(
        "==== redacted local answer ====\n{}",
        redact_sdp(&answer_sdp)
    );
    print_sdp_evidence("local-answer", &answer_sdp);
    write_file_atomic(&answer_path, &answer_sdp).await;
    println!("wrote={}", answer_path.display());

    tokio::time::timeout(Duration::from_secs(10), pc.wait_for_connected())
        .await
        .expect("timeout Connected")
        .expect("Connected");
    println!("role=answer peer=Connected");

    let t = pc.get_transceivers();
    assert_eq!(t.len(), 1, "expected one audio transceiver");
    let source = install_sender(&t[0], 3002, "sip-audio-mini-answer");
    let sample = first_audio_arrives(source, &t[0])
        .await
        .expect("MediaSample::Audio did not arrive on answer within 8s");
    println!(
        "first_audio_sample=MediaSample::Audio bytes={} clock_rate={} rtp_timestamp={}",
        sample.data.len(),
        sample.clock_rate,
        sample.rtp_timestamp
    );
    println!("PASS: answer role negotiated + MediaSample::Audio");
    let _ = wait_for_file(&dir.join("offer.done"), Duration::from_secs(10)).await;
    tokio::time::sleep(Duration::from_millis(200)).await;
    pc.close();
}

#[tokio::main]
async fn main() {
    println!("lesson=0030-sip-audio-mini");
    println!("kind=teaching-reference (not an official example, not a phone, not a SIP UA)");
    println!("start=RtcConfiguration::sip() (Connectivity::Sdp x Keying::None)");
    println!("additions=bind_ips=127.0.0.1; media_capabilities=PCMU only; explicit non-zero SSRC");
    println!("exchange=SDP files (offer.sdp / answer.sdp)");

    let (role, dir) = parse_args();
    println!("role={role}");
    println!("dir={}", dir.display());

    match role.as_str() {
        "offer" => run_offer(&dir).await,
        "answer" => run_answer(&dir).await,
        _ => unreachable!(),
    }
}
