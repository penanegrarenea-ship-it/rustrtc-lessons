//! Lesson 31 validation: GCC / TWCC on an audio-only webrtc() loopback.
//!
//! Honesty: official tests/gcc_twcc.rs pumps VP8 video. This crate pumps
//! PCMU audio only. The library does not throttle PCMU (CBR ~64 kbps);
//! we only observe transport-cc negotiation and target_bitrate moving off
//! START_BITRATE_BPS. Teaching reference — not an official example.

use anyhow::{anyhow, Result};
use bytes::Bytes;
use rustrtc::config::{AudioCapability, MediaCapabilities};
use rustrtc::media::frame::{AudioFrame, MediaKind as TrackKind, MediaSample};
use rustrtc::media::track::sample_track;
use rustrtc::sdp::TRANSPORT_CC_URI;
use rustrtc::transports::ice::IceGathererState;
use rustrtc::{
    MediaKind, PeerConnection, RtcConfiguration, RtpCodecParameters, TransceiverDirection,
};
use std::time::Duration;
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
    config.enable_gcc = true;
    // Audio only: no video m-line. PCMU CBR — estimate is observational.
    // Honesty: GccBandwidthEstimator is installed only inside the
    // nack_enabled branch of add_track (peer_connection.rs ~1471–1478).
    // Default AudioCapability::pcmu()/opus() have empty rtcp_fbs, so without
    // adding "nack" the sender's target_bitrate stays None even with
    // enable_gcc=true. This is a pin coupling, not an audio codec property.
    let mut pcmu = AudioCapability::pcmu();
    pcmu.rtcp_fbs = vec!["nack".to_string()];
    config.media_capabilities = Some(MediaCapabilities {
        audio: vec![pcmu],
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
    if t.starts_with("a=extmap:") && t.contains("transport-wide-cc") {
        if let Some(rest) = t.strip_prefix("a=extmap:") {
            let mut bits = rest.splitn(2, ' ');
            let _id = bits.next();
            let uri = bits.next().unwrap_or("");
            return Some(format!("a=extmap:[id] {uri}"));
        }
    }
    if t.starts_with("a=rtcp-fb:") {
        return Some(t.to_string());
    }
    if t.starts_with("a=rtpmap:") || t.starts_with("a=sendrecv") || t.starts_with("a=rtcp-mux") {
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

#[tokio::main]
async fn main() -> Result<()> {
    let pc1 = PeerConnection::new(audio_only_webrtc());
    let pc2 = PeerConnection::new(audio_only_webrtc());

    let (source, track, _) = sample_track(TrackKind::Audio, 200);
    let sender = pc1.add_track(track, pcmu_params())?;
    pc2.add_transceiver(MediaKind::Audio, TransceiverDirection::RecvOnly);

    let _ = pc1.create_offer().await?;
    wait_gather_complete(&pc1).await;
    let offer = pc1.create_offer().await?;
    pc1.set_local_description(offer.clone())?;
    print_redacted_local("offer", &offer.to_sdp_string());
    pc2.set_remote_description(offer).await?;
    let _ = pc2.create_answer().await?;
    wait_gather_complete(&pc2).await;
    let answer = pc2.create_answer().await?;
    pc2.set_local_description(answer.clone())?;
    print_redacted_local("answer", &answer.to_sdp_string());
    pc1.set_remote_description(answer).await?;

    tokio::try_join!(pc1.wait_for_connected(), pc2.wait_for_connected())?;
    println!("both peers Connected");

    let extmap = pc1
        .get_transceivers()
        .first()
        .map(|t| t.get_extmap())
        .unwrap_or_default();
    let tcc = extmap
        .iter()
        .find(|(_, uri)| uri.as_str() == TRANSPORT_CC_URI)
        .map(|(id, _)| *id);
    match tcc {
        Some(id) => println!(
            "transport-cc negotiated extmap_id_present={} (id redacted in public logs)",
            id > 0
        ),
        None => {
            return Err(anyhow!(
                "transport-cc extmap missing on audio-only offer; got {extmap:?}"
            ));
        }
    }

    let start = rustrtc::media::gcc::START_BITRATE_BPS;
    println!(
        "initial target_bitrate={:?} (START={start})",
        sender.target_bitrate()
    );

    // Pump PCMU 20 ms frames (160 bytes @ 8 kHz).
    let send_task = tokio::spawn(async move {
        let mut seq = 0u32;
        loop {
            let frame = AudioFrame {
                rtp_timestamp: seq.wrapping_mul(160),
                clock_rate: 8000,
                data: Bytes::from(vec![0xFFu8; 160]),
                ..Default::default()
            };
            if source.send(MediaSample::Audio(frame)).is_err() {
                break;
            }
            seq += 1;
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    });

    let moved = timeout(Duration::from_secs(25), async {
        loop {
            if let Some(bitrate) = sender.target_bitrate()
                && bitrate != start
            {
                break bitrate;
            }
            tokio::time::sleep(Duration::from_millis(200)).await;
        }
    })
    .await;

    send_task.abort();

    let bitrate = match moved {
        Ok(b) => b,
        Err(_) => {
            return Err(anyhow!(
                "GCC target_bitrate never moved off {start} on audio-only path"
            ));
        }
    };

    println!("GCC-AUDIO-OK target_bitrate={bitrate} bps (moved off START={start})");
    println!(
        "note: PCMU payload stays CBR ~64000 bps; library does not throttle sends; \
         MIN/MAX constants are video-scale (MIN={}, MAX={})",
        rustrtc::media::gcc::MIN_BITRATE_BPS,
        rustrtc::media::gcc::MAX_BITRATE_BPS
    );

    let rx = sender
        .subscribe_target_bitrate()
        .expect("estimator must be installed when enable_gcc");
    println!("subscribe_target_bitrate current={}", *rx.borrow());

    // Contrast: sip() path must NOT advertise transport-cc.
    let sip_pc = PeerConnection::new({
        let mut c = RtcConfiguration::sip();
        c.enable_gcc = true;
        c.media_capabilities = Some(MediaCapabilities {
            audio: vec![AudioCapability::pcmu()],
            video: vec![],
            application: None,
            image: vec![],
        });
        c
    });
    let (_s, sip_track, _) = sample_track(TrackKind::Audio, 10);
    let _ = sip_pc.add_track(sip_track, pcmu_params())?;
    let sip_offer = sip_pc.create_offer().await?;
    let sip_sdp = sip_offer.to_sdp_string();
    let sip_has_tcc = sip_sdp.contains("transport-wide-cc");
    println!(
        "contrast sip()+enable_gcc=true webrtc_extensions=false transport-cc_in_offer={sip_has_tcc}"
    );
    if sip_has_tcc {
        return Err(anyhow!(
            "unexpected: sip() offer advertised transport-cc"
        ));
    }

    println!("PASS: audio-only GCC observed estimate move + sip() contrast ok");
    Ok(())
}
