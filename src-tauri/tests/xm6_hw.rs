#![cfg(windows)]
//! Needs a WH-1000XM6 connected to this PC and on someone's head, and Resonance quit. Run one test at a time:
//! cargo test --manifest-path src-tauri/Cargo.toml --test xm6_hw <name> -- --ignored --nocapture
use std::{sync::Arc, time::Duration};

use resonance_lib::headset::{
    device::{HeadsetConnector, HeadsetDevice},
    model::{AmbientMode, HeadsetCommand},
    sony::SonyConnector,
};

async fn xm6() -> Arc<dyn HeadsetDevice> {
    SonyConnector.connect(None).await.expect("couldn't connect").expect("no WH-1000XM6 is connected to Windows")
}

fn show(d: &dyn HeadsetDevice) {
    let s = d.state();
    println!("   now: {:?}, {:?}, battery {:?}", s.ambient_mode, s.ambient, s.battery.map(|b| b.level));
}

/// Steps through every noise-control change with time to hear each one, then puts everything back.
#[tokio::test]
#[ignore = "changes the headphones' noise control"]
async fn xm6_noise_control() {
    use HeadsetCommand::*;
    let d = xm6().await;
    let before = d.state();
    let ambient = before.ambient.clone().expect("no ambient settings");
    show(d.as_ref());
    let steps = [
        (
            "Ambient sound, loudest",
            vec![
                SetAutoAmbient { enabled: false },
                SetAmbientLevel { level: 20 },
                SetAmbientMode { mode: AmbientMode::Transparency },
            ],
        ),
        ("Ambient sound, quietest", vec![SetAmbientLevel { level: 1 }]),
        ("Focus on voice", vec![SetAmbientLevel { level: 20 }, SetFocusOnVoice { enabled: true }]),
        ("Automatic level", vec![SetAutoAmbient { enabled: true }]),
        ("Off", vec![SetAmbientMode { mode: AmbientMode::Normal }]),
        ("Noise cancelling", vec![SetAmbientMode { mode: AmbientMode::NoiseCanceling }]),
    ];
    let restore = vec![
        SetAmbientLevel { level: ambient.level },
        SetAutoAmbient { enabled: ambient.auto_level },
        SetFocusOnVoice { enabled: ambient.focus_on_voice },
        SetAmbientMode { mode: before.ambient_mode.expect("no mode") },
    ];
    let mut failures = Vec::new();
    for (name, commands) in steps.into_iter().chain([("Back to how it was", restore)]) {
        println!("{name}");
        for c in commands {
            if let Err(e) = d.execute(&c).await {
                println!("   {c:?} failed: {e}");
                failures.push(c);
            }
        }
        show(d.as_ref());
        tokio::time::sleep(Duration::from_secs(4)).await;
    }
    assert!(failures.is_empty(), "failed: {failures:?}");
    assert_eq!((d.state().ambient_mode, d.state().ambient), (before.ambient_mode, before.ambient));
}

/// Prints changes made with the NC/AMB button for 20 seconds.
#[tokio::test]
#[ignore = "needs someone to press the NC/AMB button"]
async fn xm6_button() {
    let d = xm6().await;
    let first = d.state().ambient_mode;
    let mut changes = d.watch_for_changes();
    println!("Press the NC/AMB button a few times");
    let mut seen = false;
    let _ = tokio::time::timeout(Duration::from_secs(20), async {
        while changes.changed().await.is_ok() {
            seen |= d.state().ambient_mode != first;
            show(d.as_ref());
        }
    })
    .await;
    assert!(seen, "no mode change arrived");
}

#[tokio::test]
#[ignore = "switches the headphones off"]
async fn xm6_power_off() {
    let d = xm6().await;
    assert!(d.state().can_power_off);
    d.execute(&HeadsetCommand::PowerOff).await.expect("power off failed");
    println!("Power off sent. The headphones should switch off now.");
}
