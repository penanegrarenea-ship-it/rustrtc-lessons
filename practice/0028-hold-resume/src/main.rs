//! In-process sip() Hold / Resume direction renegotiation for lesson 28.
//!
//! Two PeerConnections in one process, both starting from
//! `RtcConfiguration::sip()` (Connectivity::Sdp × Keying::None). Audio only.
//! Three phases, SDP-string offer/answer only (no SIP methods):
//!   1) initial sendrecv — bidirectional MediaSample::Audio
//!   2) holder set_direction(SendOnly) — held egress stops
//!   3) holder set_direction(SendRecv) — bidirectional again
//! Connected-only or SDP-only is not a pass. Exit 0 only if all three pass.
//!
//! Teaching reference — not an official example, not a phone, not a SIP UA.

use bytes::Bytes;
use rustrtc::config::{AudioCapability, MediaCapabilities};
use rustrtc::media::MediaStreamTrack;
use rustrtc::media::frame::{AudioFrame, MediaKind as TrackKind, MediaSample};
use rustrtc::media::track::{sample_track, SampleStreamSource};
use rustrtc::peer_connection::{RtpSender, RtpTransceiver, SignalingState};
use rustrtc::{
    MediaKind, PeerConnection, RtcConfiguration, RtpCodecParameters, SdpType, SessionDescription,
    TransceiverDirection,
};
use std::sync::Arc;
use std::time::Duration;

fn pcmu_params() -> RtpCodecParameters {
    RtpCodecParameters {
        payload_type: 0,
        name: "PCMU".to_string(),
        clock_rate: 8000,
        channels: 1,
    }
}

/// Start from `sip()`. Add only what this program proves it needs.
/// Do not change `connectivity` or `keying`. Keep Keying::None so hold/resume
/// is not mixed with SDES re-keying (README ~269–271 is out of scope here).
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

fn m_port(sdp: &str) -> Option<String> {
    sdp.lines().find_map(|line| {
        line.strip_prefix("m=").and_then(|rest| {
            let parts: Vec<&str> = rest.split_whitespace().collect();
            parts.get(1).map(|p| (*p).to_string())
        })
    })
}

fn mid_attrs(sdp: &str) -> Vec<String> {
    sdp.lines()
        .filter(|line| line.starts_with("a=mid:"))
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

fn print_sdp_evidence(label: &str, sdp: &str) {
    println!("==== SDP evidence ({label}, redacted field list) ====");
    println!("m_protocols={:?}", m_protocols(sdp));
    println!("direction_attrs={:?}", direction_attrs(sdp));
    println!("mid_attrs={:?}", mid_attrs(sdp));
    println!("has_RTP/AVP={}", sdp.contains("RTP/AVP"));
    println!("has_RTP/SAVP={}", sdp.contains("RTP/SAVP"));
    println!("has_a=crypto={}", has_line_prefix(sdp, "a=crypto:"));
    println!("has_a=fingerprint={}", has_line_prefix(sdp, "a=fingerprint:"));
    println!("has_a=ice-ufrag={}", has_line_prefix(sdp, "a=ice-ufrag:"));
    for line in sdp.lines() {
        if line.starts_with("m=")
            || line.starts_with("a=rtpmap:")
            || line.starts_with("a=fmtp:")
            || matches!(
                line.trim(),
                "a=sendrecv" | "a=sendonly" | "a=recvonly" | "a=inactive"
            )
            || line.starts_with("a=mid:")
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

fn assert_direction(label: &str, sdp: &str, expected: &str) {
    let attrs = direction_attrs(sdp);
    assert!(
        attrs.iter().any(|a| a == expected),
        "{label}: expected {expected}, got {attrs:?}"
    );
}

/// Offer/answer as SDP strings only — no SIP methods, no re-INVITE headers.
async fn negotiate(offerer: &PeerConnection, answerer: &PeerConnection) -> (String, String) {
    let _ = offerer.create_offer().await.expect("offer gather");
    offerer.wait_for_gathering_complete().await;
    let offer = offerer.create_offer().await.expect("create_offer");
    offerer
        .set_local_description(offer.clone())
        .expect("set_local offer");
    let offer_sdp = offer.to_sdp_string();

    answerer
        .set_remote_description(
            SessionDescription::parse(SdpType::Offer, &offer_sdp).expect("parse offer"),
        )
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

    assert_eq!(
        offerer.signaling_state(),
        SignalingState::Stable,
        "offerer must be Stable after answer"
    );
    assert_eq!(
        answerer.signaling_state(),
        SignalingState::Stable,
        "answerer must be Stable after answer"
    );
    (offer_sdp, answer_sdp)
}

struct Pump {
    handle: tokio::task::JoinHandle<()>,
}

impl Pump {
    fn start(source: SampleStreamSource) -> Self {
        Self {
            handle: tokio::spawn(async move {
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
            }),
        }
    }
}

impl Drop for Pump {
    fn drop(&mut self) {
        self.handle.abort();
    }
}

fn packets_sent(t: &Arc<RtpTransceiver>) -> u32 {
    t.sender().expect("sender").packets_sent()
}

async fn receives_audio_within(t: &Arc<RtpTransceiver>, window: Duration) -> bool {
    let track = t.receiver().expect("receiver").track();
    matches!(
        tokio::time::timeout(window, track.recv()).await,
        Ok(Ok(MediaSample::Audio(_)))
    )
}

/// True if packets_sent increases during `window` while a pump is feeding.
async fn egress_increases(t: &Arc<RtpTransceiver>, window: Duration) -> bool {
    let before = packets_sent(t);
    tokio::time::sleep(window).await;
    packets_sent(t) > before
}

#[tokio::main]
async fn main() {
    println!("lesson=0028-hold-resume");
    println!("kind=teaching-reference (not an official example, not a phone call, not SIP signaling)");
    println!("start=RtcConfiguration::sip() (Connectivity::Sdp x Keying::None)");
    println!("additions=bind_ips=127.0.0.1; media_capabilities=PCMU only; explicit non-zero SSRC");
    println!("hold=holder set_direction(SendOnly) then second offer/answer as SDP strings");
    println!("resume=holder set_direction(SendRecv) then third offer/answer as SDP strings");

    let holder = PeerConnection::new(sip_audio_config());
    let held = PeerConnection::new(sip_audio_config());
    holder.add_transceiver(MediaKind::Audio, TransceiverDirection::SendRecv);
    held.add_transceiver(MediaKind::Audio, TransceiverDirection::SendRecv);

    // ---- Phase 0: initial offer/answer ----
    let (offer0, answer0) = negotiate(&holder, &held).await;
    if let Ok(path) = std::env::var("RUSTRTC_0028_UNREDACTED") {
        let body = format!(
            "==== UNREDACTED INITIAL OFFER ====\n{offer0}\n==== UNREDACTED INITIAL ANSWER ====\n{answer0}\n"
        );
        std::fs::write(&path, &body).expect("write unredacted sdp");
        println!("wrote_unredacted_initial={path}");
    }
    println!("==== redacted initial offer ====\n{}", redact_sdp(&offer0));
    println!("==== redacted initial answer ====\n{}", redact_sdp(&answer0));
    print_sdp_evidence("initial-offer", &offer0);
    print_sdp_evidence("initial-answer", &answer0);
    assert_plain_rtp("initial-offer", &offer0);
    assert_plain_rtp("initial-answer", &answer0);
    assert_direction("initial-offer", &offer0, "a=sendrecv");
    assert_direction("initial-answer", &answer0, "a=sendrecv");

    let port0_offer = m_port(&offer0).expect("offer m= port");
    let port0_answer = m_port(&answer0).expect("answer m= port");
    let mid0_offer = mid_attrs(&offer0);
    let mid0_answer = mid_attrs(&answer0);

    tokio::time::timeout(Duration::from_secs(10), async {
        tokio::try_join!(holder.wait_for_connected(), held.wait_for_connected())
    })
    .await
    .expect("timeout waiting for Connected")
    .expect("Connected");
    println!("both_peers=Connected");

    let t_holder = holder.get_transceivers()[0].clone();
    let t_held = held.get_transceivers()[0].clone();
    let src_holder = install_sender(&t_holder, 2801, "hold-resume-holder");
    let src_held = install_sender(&t_held, 2802, "hold-resume-held");
    let _pump_holder = Pump::start(src_holder);
    let _pump_held = Pump::start(src_held);

    // ---- Phase 1: bidirectional media ----
    println!("==== PHASE 1: initial sendrecv media ====");
    let holder_got = receives_audio_within(&t_holder, Duration::from_secs(5)).await;
    let held_got = receives_audio_within(&t_held, Duration::from_secs(5)).await;
    assert!(holder_got, "PHASE1 FAIL: holder did not receive MediaSample::Audio");
    assert!(held_got, "PHASE1 FAIL: held did not receive MediaSample::Audio");
    let holder_egress = egress_increases(&t_holder, Duration::from_millis(800)).await;
    let held_egress = egress_increases(&t_held, Duration::from_millis(800)).await;
    assert!(holder_egress, "PHASE1 FAIL: holder packets_sent did not increase");
    assert!(held_egress, "PHASE1 FAIL: held packets_sent did not increase");
    println!(
        "phase1=PASS bidirectional MediaSample::Audio; holder_packets={} held_packets={}",
        packets_sent(&t_holder),
        packets_sent(&t_held)
    );

    // ---- Phase 2: Hold (RFC 3264 §8.4: previously sendrecv → offer sendonly) ----
    println!("==== PHASE 2: Hold (holder SendOnly) ====");
    t_holder.set_direction(TransceiverDirection::SendOnly);
    let (offer_hold, answer_hold) = negotiate(&holder, &held).await;
    if let Ok(path) = std::env::var("RUSTRTC_0028_UNREDACTED") {
        use std::io::Write;
        let mut f = std::fs::OpenOptions::new()
            .append(true)
            .open(&path)
            .expect("append unredacted");
        writeln!(
            f,
            "==== UNREDACTED HOLD OFFER ====\n{offer_hold}\n==== UNREDACTED HOLD ANSWER ====\n{answer_hold}"
        )
        .ok();
    }
    println!("==== redacted hold offer ====\n{}", redact_sdp(&offer_hold));
    println!("==== redacted hold answer ====\n{}", redact_sdp(&answer_hold));
    print_sdp_evidence("hold-offer", &offer_hold);
    print_sdp_evidence("hold-answer", &answer_hold);
    assert_plain_rtp("hold-offer", &offer_hold);
    assert_plain_rtp("hold-answer", &answer_hold);
    assert_direction("hold-offer", &offer_hold, "a=sendonly");
    // answer_direction(SendOnly) = RecvOnly; create_answer intersects with desired.
    assert_direction("hold-answer", &answer_hold, "a=recvonly");
    assert_eq!(
        holder.signaling_state(),
        SignalingState::Stable,
        "must be Stable after hold exchange"
    );
    assert_eq!(held.signaling_state(), SignalingState::Stable);

    // Transport reuse: same mid and same m= ports (no ICE restart / no new path).
    assert_eq!(mid_attrs(&offer_hold), mid0_offer, "hold offer mid must stay");
    assert_eq!(mid_attrs(&answer_hold), mid0_answer, "hold answer mid must stay");
    assert_eq!(
        m_port(&offer_hold).as_ref(),
        Some(&port0_offer),
        "hold offer m= port must reuse transport"
    );
    assert_eq!(
        m_port(&answer_hold).as_ref(),
        Some(&port0_answer),
        "hold answer m= port must reuse transport"
    );

    // Held egress must stop (answerer is recvonly; send_permitted false).
    let held_before = packets_sent(&t_held);
    tokio::time::sleep(Duration::from_millis(1200)).await;
    let held_after = packets_sent(&t_held);
    assert_eq!(
        held_after, held_before,
        "PHASE2 FAIL: held packets_sent still rising during hold ({held_before} -> {held_after})"
    );
    // Holder may still send (sendonly); held should still be able to receive.
    let holder_still_sends = egress_increases(&t_holder, Duration::from_millis(800)).await;
    assert!(
        holder_still_sends,
        "PHASE2 FAIL: holder sendonly should still egress (MOH-style)"
    );
    let held_still_receives = receives_audio_within(&t_held, Duration::from_secs(3)).await;
    assert!(
        held_still_receives,
        "PHASE2 FAIL: held should still receive from sendonly holder"
    );
    // Holder should NOT receive new audio from held (held egress gated).
    // Drain any in-flight samples first by waiting, then check no new sample.
    // Use packets_sent freeze as the authoritative held-egress stop signal;
    // additionally check holder does not keep receiving fresh audio.
    let holder_quiet = !receives_audio_within(&t_holder, Duration::from_millis(1500)).await;
    // In-flight packets may still arrive briefly; the hard gate is packets_sent.
    println!(
        "phase2=PASS hold Stable; offer=sendonly answer=recvonly; held_packets frozen {}→{}; holder still sends; held still receives; holder_quiet_window={}",
        held_before, held_after, holder_quiet
    );

    // ---- Phase 3: Resume ----
    println!("==== PHASE 3: Resume (holder SendRecv) ====");
    t_holder.set_direction(TransceiverDirection::SendRecv);
    let (offer_resume, answer_resume) = negotiate(&holder, &held).await;
    if let Ok(path) = std::env::var("RUSTRTC_0028_UNREDACTED") {
        use std::io::Write;
        let mut f = std::fs::OpenOptions::new()
            .append(true)
            .open(&path)
            .expect("append unredacted");
        writeln!(
            f,
            "==== UNREDACTED RESUME OFFER ====\n{offer_resume}\n==== UNREDACTED RESUME ANSWER ====\n{answer_resume}"
        )
        .ok();
    }
    println!("==== redacted resume offer ====\n{}", redact_sdp(&offer_resume));
    println!(
        "==== redacted resume answer ====\n{}",
        redact_sdp(&answer_resume)
    );
    print_sdp_evidence("resume-offer", &offer_resume);
    print_sdp_evidence("resume-answer", &answer_resume);
    assert_plain_rtp("resume-offer", &offer_resume);
    assert_plain_rtp("resume-answer", &answer_resume);
    assert_direction("resume-offer", &offer_resume, "a=sendrecv");
    assert_direction("resume-answer", &answer_resume, "a=sendrecv");
    assert_eq!(holder.signaling_state(), SignalingState::Stable);
    assert_eq!(held.signaling_state(), SignalingState::Stable);
    assert_eq!(mid_attrs(&offer_resume), mid0_offer, "resume mid must stay");
    assert_eq!(
        m_port(&offer_resume).as_ref(),
        Some(&port0_offer),
        "resume offer m= port must reuse transport"
    );
    assert_eq!(
        m_port(&answer_resume).as_ref(),
        Some(&port0_answer),
        "resume answer m= port must reuse transport"
    );

    let held_resumes = egress_increases(&t_held, Duration::from_millis(1200)).await;
    assert!(
        held_resumes,
        "PHASE3 FAIL: held packets_sent did not resume after SendRecv"
    );
    let holder_got_again = receives_audio_within(&t_holder, Duration::from_secs(5)).await;
    let held_got_again = receives_audio_within(&t_held, Duration::from_secs(5)).await;
    assert!(
        holder_got_again,
        "PHASE3 FAIL: holder did not receive MediaSample::Audio after resume"
    );
    assert!(
        held_got_again,
        "PHASE3 FAIL: held did not receive MediaSample::Audio after resume"
    );
    println!(
        "phase3=PASS resume Stable; bidirectional MediaSample::Audio again; holder_packets={} held_packets={}",
        packets_sent(&t_holder),
        packets_sent(&t_held)
    );

    println!("PASS: phase1 media + phase2 held-egress-stop + phase3 resume");
    println!(
        "ssrc_note=holder_and_held used explicit non-zero SSRCs via RtpSender::builder (values redacted in public logs)"
    );

    holder.close();
    held.close();
}
