use resonance_lib::headset::{
    device::HeadsetConnector,
    model::{AmbientMode, HeadsetCommand},
    LibConnector,
};

/// Needs the real Space One switched on and connected to this PC.
#[tokio::test(flavor = "multi_thread")]
#[ignore]
async fn real_space_one_reads_and_restores_ambient_mode() {
    let dir = tempfile::tempdir().unwrap();
    let connector = LibConnector::open(dir.path().join("openscq30.sqlite"), false).await.expect("session");
    let found = connector.connect(None).await.expect("connect").expect("Space One not found — is it on and paired?");
    let before = found.state();
    println!("{before:#?}");
    assert!(before.battery.is_some(), "battery level should be reported");
    let original = before.ambient_mode.expect("ambient mode");
    let other = if original == AmbientMode::Normal { AmbientMode::Transparency } else { AmbientMode::Normal };

    found.execute(&HeadsetCommand::SetAmbientMode { mode: other }).await.unwrap();
    tokio::time::sleep(std::time::Duration::from_millis(500)).await;
    assert_eq!(found.state().ambient_mode, Some(other));

    found.execute(&HeadsetCommand::SetAmbientMode { mode: original }).await.unwrap();
}
