//! Lesson 32 validation: audio-only SFU forward via MediaRelay.
//!
//! Honesty: official examples/rustrtc_sfu.rs + examples/static/sfu.html are a
//! multi-user *video* conferencing demo (getUserMedia video+audio, video grid,
//! PLI loops). This crate keeps PCMU audio only and never opens a browser.
//! Teaching reference — not an official example, not the user's own program.

use anyhow::{anyhow, Result};
use bytes::Bytes;
use rustrtc::config::{AudioCapability, MediaCapabilities};
use rustrtc::media::frame::{AudioFrame, MediaKind as TrackKind, MediaSample};
use rustrtc::media::track::{sample_track, MediaRelay, SampleStreamTrack};
use rustrtc::media::MediaStreamTrack;
use rustrtc::peer_connection::PeerConnectionEvent;
use rustrtc::transports::ice::IceGathererState;
use rustrtc::{
    MediaKind, PeerConnection, RtcConfiguration, RtpCodecParameters, TransceiverDirection,
};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::oneshot;
use tokio::time::timeout;

fn pcmu_params() -> RtpCodecParameters {
    RtpCodecParameters {
        payload_type: 0,
        name: "PCMU".to_string(),
        clock_rate: 8000,
        channels: 1,
    }
}

fn audio_only_webrtc() -> RtcConfiguration {
    let mut config = RtcConfiguration::webrtc();
    // SFU talking to WebRTC peers needs ICE × DTLS and webrtc_extensions.
    // Do not use sip() as an SFU recipe at this pin.
    config.media_capabilities = Some(MediaCapabilities {
        audio: vec![AudioCapability::pcmu()],
        video: vec![],
        application: None,
        image: vec![],
    });
    config
}

async fn wait_gather_complete(pc: &PeerConnection) {
    loop {
        if pc.ice_transport().gather_state() == IceGathererState::Complete {
            break;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}

async fn connect_pair(offerer: &PeerConnection, answerer: &PeerConnection) -> Result<()> {
    let _ = offerer.create_offer().await?;
    wait_gather_complete(offerer).await;
    let offer = offerer.create_offer().await?;
    offerer.set_local_description(offer.clone())?;
    answerer.set_remote_description(offer).await?;
    let _ = answerer.create_answer().await?;
    wait_gather_complete(answerer).await;
    let answer = answerer.create_answer().await?;
    answerer.set_local_description(answer.clone())?;
    offerer.set_remote_description(answer).await?;
    tokio::try_join!(offerer.wait_for_connected(), answerer.wait_for_connected())?;
    Ok(())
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
        || t.starts_with("a=mid:")
        || t.starts_with("a=msid:")
    {
        return Some(t.to_string());
    }
    if t.starts_with("a=fingerprint:") {
        return Some("a=fingerprint:sha-256 [redacted]".to_string());
    }
    if t.starts_with("a=ice-ufrag:") {
        return Some("a=ice-ufrag:[redacted]".to_string());
    }
    if t.starts_with("a=ice-pwd:") {
        return Some("a=ice-pwd:[redacted]".to_string());
    }
    if t.starts_with("a=crypto:") {
        return Some("a=crypto:[tag] [suite] inline:\\<redacted>".to_string());
    }
    if t.starts_with("a=candidate:") {
        return Some("a=candidate:[redacted]".to_string());
    }
    None
}

fn print_redacted_local(label: &str, sdp: &str) {
    println!("--- redacted local SDP ({label}) ---");
    for line in sdp.lines() {
        if let Some(r) = redact_sdp_line(line) {
            println!("{r}");
        }
    }
    println!("--- end ---");
}

async fn phase_relay_unit() -> Result<()> {
    // Mirrors src/media/track.rs relay_fan_out_delivers_samples (audio).
    let (source, track, _) = sample_track(TrackKind::Audio, 8);
    let relay = MediaRelay::with_capacity(track, 32);
    let a = relay.subscribe();
    let b = relay.subscribe();
    let frame = AudioFrame {
        rtp_timestamp: 0,
        clock_rate: 8000,
        data: Bytes::from_static(&[0xFFu8; 160]),
        ..Default::default()
    };
    source.send_audio(frame).unwrap();
    let sa = a.recv().await?;
    let sb = b.recv().await?;
    match (sa, sb) {
        (MediaSample::Audio(x), MediaSample::Audio(y)) => {
            println!(
                "phase_relay_unit ok bytes_a={} bytes_b={} clock={}",
                x.data.len(),
                y.data.len(),
                x.clock_rate
            );
        }
        _ => return Err(anyhow!("relay unit expected MediaSample::Audio")),
    }
    Ok(())
}

async fn drain_audio(pc: PeerConnection, count: Arc<AtomicUsize>, bytes: Arc<AtomicUsize>) {
    while let Some(event) = pc.recv().await {
        if let PeerConnectionEvent::Track(transceiver) = event {
            if let Some(receiver) = transceiver.receiver() {
                let track = receiver.track();
                while let Ok(sample) = track.recv().await {
                    if let MediaSample::Audio(f) = sample {
                        count.fetch_add(1, Ordering::SeqCst);
                        bytes.fetch_add(f.data.len(), Ordering::SeqCst);
                    }
                }
            }
            break;
        }
    }
}

#[tokio::main]
async fn main() -> Result<()> {
    println!("lesson=0032-sfu-audio pin=f1b59bf path-dep validation");
    println!(
        "honesty: official rustrtc_sfu is video+audio browser demo; this lab is PCMU audio only"
    );

    let sip = RtcConfiguration::sip();
    println!(
        "sip_contrast webrtc_extensions={} (SFU lab uses webrtc())",
        sip.webrtc_extensions
    );
    let webrtc = RtcConfiguration::webrtc();
    println!(
        "webrtc_path webrtc_extensions={}",
        webrtc.webrtc_extensions
    );

    phase_relay_unit().await?;

    // Topology (audio only):
    //   pub  --  sfu_in
    //              |
    //           MediaRelay  (forward loop from remote Track)
    //           /        \
    //      sfu_out_a   sfu_out_b
    //         |           |
    //       sub_a       sub_b

    let pub_pc = PeerConnection::new(audio_only_webrtc());
    let sfu_in = PeerConnection::new(audio_only_webrtc());
    let sfu_out_a = PeerConnection::new(audio_only_webrtc());
    let sfu_out_b = PeerConnection::new(audio_only_webrtc());
    let sub_a = PeerConnection::new(audio_only_webrtc());
    let sub_b = PeerConnection::new(audio_only_webrtc());

    let (track_tx, track_rx) = oneshot::channel::<Arc<SampleStreamTrack>>();
    let sfu_in_ev = sfu_in.clone();
    tokio::spawn(async move {
        while let Some(event) = sfu_in_ev.recv().await {
            if let PeerConnectionEvent::Track(transceiver) = event {
                if let Some(receiver) = transceiver.receiver() {
                    let _ = track_tx.send(receiver.track());
                }
                break;
            }
        }
    });

    let (src, local_track, _) = sample_track(TrackKind::Audio, 200);
    let _sender = pub_pc.add_track(local_track, pcmu_params())?;
    sfu_in.add_transceiver(MediaKind::Audio, TransceiverDirection::RecvOnly);

    connect_pair(&pub_pc, &sfu_in).await?;
    println!("publisher_leg Connected");

    let remote = timeout(Duration::from_secs(5), track_rx)
        .await
        .map_err(|_| anyhow!("timeout waiting Track on sfu_in"))?
        .map_err(|_| anyhow!("track channel closed"))?;
    println!("sfu_in got remote track kind={:?}", remote.kind());

    // Official SFU pattern: sample_track + MediaRelay::with_capacity, then
    // forward loop clearing Audio payload_type; add_track_with_stream_id to
    // other peers. stream_id here is a teaching label, not a real user id.
    let (relay_source, relay_base, _) = sample_track(TrackKind::Audio, 200);
    let relay = MediaRelay::with_capacity(relay_base, 500);
    let forward_track = remote.clone();
    tokio::spawn(async move {
        while let Ok(mut sample) = forward_track.recv().await {
            match &mut sample {
                MediaSample::Audio(f) => {
                    f.payload_type = None;
                    if f.data.is_empty() {
                        continue;
                    }
                }
                MediaSample::Video(_) => continue,
            }
            if relay_source.send(sample).is_err() {
                break;
            }
        }
    });

    let relay_a = relay.subscribe();
    let relay_b = relay.subscribe();
    sfu_out_a.add_track_with_stream_id(relay_a, "pub".into(), pcmu_params())?;
    sfu_out_b.add_track_with_stream_id(relay_b, "pub".into(), pcmu_params())?;
    sub_a.add_transceiver(MediaKind::Audio, TransceiverDirection::RecvOnly);
    sub_b.add_transceiver(MediaKind::Audio, TransceiverDirection::RecvOnly);

    connect_pair(&sfu_out_a, &sub_a).await?;
    println!("subscriber_a_leg Connected");
    if let Some(local) = sfu_out_a.local_description() {
        print_redacted_local("sfu_out_a local", &local.to_sdp_string());
    }
    connect_pair(&sfu_out_b, &sub_b).await?;
    println!("subscriber_b_leg Connected");

    let count_a = Arc::new(AtomicUsize::new(0));
    let count_b = Arc::new(AtomicUsize::new(0));
    let bytes_a = Arc::new(AtomicUsize::new(0));
    let bytes_b = Arc::new(AtomicUsize::new(0));

    let task_a = tokio::spawn(drain_audio(sub_a.clone(), count_a.clone(), bytes_a.clone()));
    let task_b = tokio::spawn(drain_audio(sub_b.clone(), count_b.clone(), bytes_b.clone()));

    tokio::time::sleep(Duration::from_millis(200)).await;

    let mut ts: u32 = 0;
    for i in 0..80 {
        let frame = AudioFrame {
            rtp_timestamp: ts,
            clock_rate: 8000,
            data: Bytes::from(vec![(i as u8).wrapping_mul(3); 160]),
            ..Default::default()
        };
        ts = ts.wrapping_add(160);
        let _ = src.send_audio(frame);
        tokio::time::sleep(Duration::from_millis(20)).await;
    }

    let deadline = tokio::time::Instant::now() + Duration::from_secs(8);
    while tokio::time::Instant::now() < deadline {
        if count_a.load(Ordering::SeqCst) >= 10 && count_b.load(Ordering::SeqCst) >= 10 {
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }

    let na = count_a.load(Ordering::SeqCst);
    let nb = count_b.load(Ordering::SeqCst);
    let za = bytes_a.load(Ordering::SeqCst);
    let zb = bytes_b.load(Ordering::SeqCst);
    println!(
        "forward_result sub_a_audio_frames={} sub_b_audio_frames={} sub_a_bytes={} sub_b_bytes={}",
        na, nb, za, zb
    );

    if na < 10 || nb < 10 {
        return Err(anyhow!(
            "audio forward insufficient: need >=10 MediaSample::Audio on each subscriber"
        ));
    }

    println!("PASS audio-only SFU forward: both subscribers received MediaSample::Audio");
    println!("not_proven: browser tabs, public NAT, Windows, phone, official HTML UI");
    task_a.abort();
    task_b.abort();
    Ok(())
}
